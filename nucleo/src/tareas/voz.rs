//! Texto a voz: decide quién habla (Pocket, Supertonic o una voz clonada) y
//! lleva Supertonic (sherpa-onnx) en un proceso hijo: si el motor falla no tumba
//! la app, y tras 2 minutos sin uso se cierra y libera memoria.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::Mutex;

use super::{pocket, resultado, Entorno};
use crate::catalogo::{Apartado, Modelo};
use crate::descargas::carpeta_de_paquete;
use crate::historial;
use crate::medios::{escribir_wav, mover, nombre_libre};
use crate::motores::{comando, registrar, vigilar, Temporal};
use crate::rutas::Rutas;
use crate::trabajos::{Contexto, ResultadoTrabajo};
use crate::{Error, Resultado};

/// Argumento con el que el ejecutable se convierte en motor de voz.
pub const MARCA: &str = "--motor-voz";
pub const VOCES: u32 = 10;
/// El motor de Supertonic en el catálogo.
pub(crate) const SHERPA: &str = "sherpa";
const REPOSO: Duration = Duration::from_secs(120);
const LIMITE: usize = 20_000;

#[derive(Debug, Clone, Deserialize)]
pub struct Peticion {
    pub texto: String,
    #[serde(default)]
    pub idioma: Option<String>,
    #[serde(default)]
    pub voz: Option<String>,
    #[serde(default)]
    pub velocidad: Option<f32>,
    #[serde(default)]
    pub modelo_id: Option<String>,
}

/// Varias frases que van a un mismo WAV.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Grupo {
    pub partes: Vec<String>,
    pub salida: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pedido {
    pub modelo: PathBuf,
    pub idioma: String,
    pub sid: u32,
    pub velocidad: f32,
    pub pasos: u32,
    pub grupos: Vec<Grupo>,
}

/// Parte el texto en frases de hasta `n` letras para que la voz no se trabe
/// (igual que `trozos()` de la versión anterior).
pub fn trozos(texto: &str, n: usize) -> Vec<String> {
    let limpio = texto.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut frases: Vec<String> = Vec::new();
    let mut actual = String::new();
    let mut letras = limpio.chars().peekable();
    while let Some(c) = letras.next() {
        actual.push(c);
        let fin = matches!(c, '.' | '!' | '?' | '…' | ';') && letras.peek() == Some(&' ');
        if fin || matches!(c, '。' | '！' | '？') {
            letras.next_if_eq(&' ');
            frases.push(std::mem::take(&mut actual));
        }
    }
    frases.push(actual);

    let mut salida = Vec::new();
    let mut junto = String::new();
    for frase in frases {
        let mut frase: Vec<char> = frase.trim().chars().collect();
        while frase.len() > n {
            let ultimo = |c: char| frase[..n].iter().rposition(|&x| x == c);
            let corte = match ultimo(',') {
                Some(p) if p >= n / 3 => p,
                _ => ultimo(' ').filter(|&p| p > 0).unwrap_or(n - 1),
            };
            if !junto.is_empty() {
                salida.push(std::mem::take(&mut junto));
            }
            salida.push(frase[..=corte].iter().collect::<String>().trim().to_string());
            frase = frase[corte + 1..].iter().collect::<String>().trim().chars().collect();
        }
        if frase.is_empty() {
            continue;
        }
        if junto.chars().count() + frase.len() < n {
            if !junto.is_empty() {
                junto.push(' ');
            }
        } else if !junto.is_empty() {
            salida.push(std::mem::take(&mut junto));
        }
        junto.extend(frase);
    }
    if !junto.is_empty() {
        salida.push(junto);
    }
    salida
}

// ---------- el proceso hijo ----------

#[derive(Serialize, Deserialize, Default)]
struct Respuesta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    progreso: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    total: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn decir(r: &Respuesta) {
    let mut s = std::io::stdout().lock();
    if let Ok(t) = serde_json::to_string(r) {
        let _ = writeln!(s, "{t}");
        let _ = s.flush();
    }
}

/// Busca un archivo del modelo en la carpeta o en la subcarpeta del paquete.
fn carpeta_con(carpeta: &Path, archivo: &str) -> Option<PathBuf> {
    if carpeta.join(archivo).is_file() {
        return Some(carpeta.to_path_buf());
    }
    std::fs::read_dir(carpeta)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.join(archivo).is_file())
}

fn cargar(carpeta: &Path) -> Result<sherpa_onnx::OfflineTts, String> {
    let dentro = carpeta_con(carpeta, "tts.json").ok_or("faltan archivos de la voz")?;
    // Con nombres sueltos, los acentos de la ruta no estorban.
    std::env::set_current_dir(dentro).map_err(|e| e.to_string())?;
    let s = |f: &str| Some(f.to_string());
    let mut c = sherpa_onnx::OfflineTtsConfig::default();
    c.model.supertonic = sherpa_onnx::OfflineTtsSupertonicModelConfig {
        duration_predictor: s("duration_predictor.int8.onnx"),
        text_encoder: s("text_encoder.int8.onnx"),
        vector_estimator: s("vector_estimator.int8.onnx"),
        vocoder: s("vocoder.int8.onnx"),
        tts_json: s("tts.json"),
        unicode_indexer: s("unicode_indexer.bin"),
        voice_style: s("voice.bin"),
    };
    c.model.num_threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4) as i32);
    sherpa_onnx::OfflineTts::create(&c).ok_or_else(|| "no se pudo cargar la voz".to_string())
}

fn atender(
    pedido: &Pedido,
    motor: &mut Option<(PathBuf, sherpa_onnx::OfflineTts)>,
) -> Result<(), String> {
    if motor.as_ref().is_none_or(|(c, _)| *c != pedido.modelo) {
        *motor = None;
        *motor = Some((pedido.modelo.clone(), cargar(&pedido.modelo)?));
    }
    let tts = &motor.as_ref().ok_or("sin motor")?.1;
    let total: usize = pedido.grupos.iter().map(|g| g.partes.len()).sum();
    let mut hechas = 0;
    let config = sherpa_onnx::GenerationConfig {
        sid: pedido.sid as i32,
        speed: pedido.velocidad,
        num_steps: pedido.pasos as i32,
        extra: Some(
            [("lang".to_string(), pedido.idioma.clone().into())]
                .into_iter()
                .collect(),
        ),
        ..Default::default()
    };
    for grupo in &pedido.grupos {
        let mut audio: Vec<f32> = Vec::new();
        let mut frecuencia = 44_100;
        for parte in &grupo.partes {
            decir(&Respuesta {
                progreso: Some(hechas),
                total: Some(total as u32),
                ..Default::default()
            });
            let limpio = parte.replace('\0', " ");
            let a = tts
                .generate_with_config(&limpio, &config, None::<fn(&[f32], f32) -> bool>)
                .ok_or("el motor no generó el audio")?;
            frecuencia = a.sample_rate() as u32;
            if !audio.is_empty() {
                audio.resize(audio.len() + frecuencia as usize / 4, 0.0);
            }
            audio.extend_from_slice(a.samples());
            hechas += 1;
        }
        escribir_wav(&grupo.salida, &audio, frecuencia).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Bucle del proceso hijo: un pedido en JSON por línea (UTF-8) hasta que se
/// cierra la entrada.
pub fn servir() {
    let mut motor = None;
    for linea in std::io::stdin().lock().lines() {
        let Ok(linea) = linea else { break };
        if linea.trim().is_empty() {
            continue;
        }
        let fin = serde_json::from_str::<Pedido>(&linea)
            .map_err(|e| e.to_string())
            .and_then(|p| atender(&p, &mut motor));
        decir(&match fin {
            Ok(()) => Respuesta {
                ok: Some(true),
                ..Default::default()
            },
            Err(e) => Respuesta {
                error: Some(e),
                ..Default::default()
            },
        });
    }
}

// ---------- el lado de la app ----------

struct Proceso {
    _vigilado: crate::motores::Vigilado,
    _hijo: Child,
    entrada: ChildStdin,
    salida: Lines<BufReader<ChildStdout>>,
}

#[derive(Clone)]
pub struct MotorVoz {
    programa: PathBuf,
    args: Vec<String>,
    proceso: Arc<Mutex<Option<Proceso>>>,
    usos: Arc<AtomicU64>,
}

impl MotorVoz {
    pub fn nuevo(programa: PathBuf, args: Vec<String>) -> MotorVoz {
        MotorVoz {
            programa,
            args,
            proceso: Arc::default(),
            usos: Arc::default(),
        }
    }

    /// Este mismo ejecutable con [`MARCA`].
    pub fn propio() -> MotorVoz {
        let programa = std::env::current_exe().unwrap_or_default();
        MotorVoz::nuevo(programa, vec![MARCA.to_string()])
    }

    /// Cierra el motor (al salir de la app).
    pub fn cerrar(&self) {
        if let Ok(mut p) = self.proceso.try_lock() {
            *p = None;
        }
    }

    fn arrancar(&self) -> Resultado<Proceso> {
        let mut c = comando(&self.programa);
        c.args(&self.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut hijo = c
            .spawn()
            .map_err(|_| Error::nuevo("No se pudo arrancar el motor de voz."))?;
        let vigilado = vigilar(&hijo);
        let (Some(entrada), Some(salida)) = (hijo.stdin.take(), hijo.stdout.take()) else {
            return Err(Error::nuevo("No se pudo arrancar el motor de voz."));
        };
        Ok(Proceso {
            _hijo: hijo,
            _vigilado: vigilado,
            entrada,
            salida: BufReader::new(salida).lines(),
        })
    }

    /// Manda un pedido y espera a que termine. `avance(hechas, total)`.
    pub async fn sintetizar(
        &self,
        pedido: &Pedido,
        rutas: &Rutas,
        ctx: &Contexto,
        avance: &mut (dyn FnMut(u32, u32) + Send),
    ) -> Resultado<()> {
        let mut guardado = self.proceso.lock().await;
        self.usos.fetch_add(1, Ordering::SeqCst);
        // Se saca: si algo falla o se cancela, al soltarlo muere.
        let mut p = match guardado.take() {
            Some(p) => p,
            None => self.arrancar()?,
        };
        let mut linea = serde_json::to_string(pedido)?;
        linea.push('\n');
        let cerrado = || {
            registrar(rutas, "el motor de voz se cerró solo");
            Error::nuevo("El motor de voz se cerró. Vuelve a intentarlo.")
        };
        p.entrada
            .write_all(linea.as_bytes())
            .await
            .map_err(|_| cerrado())?;
        p.entrada.flush().await.map_err(|_| cerrado())?;
        let fin = loop {
            let l = tokio::select! {
                _ = ctx.al_cancelar() => return Err(Error::Cancelado),
                l = p.salida.next_line() => l,
            };
            let Ok(Some(l)) = l else {
                return Err(cerrado());
            };
            let Ok(r) = serde_json::from_str::<Respuesta>(&l) else {
                continue;
            };
            if let (Some(i), Some(n)) = (r.progreso, r.total) {
                avance(i, n);
            } else if r.ok == Some(true) {
                break Ok(());
            } else if let Some(e) = r.error {
                registrar(rutas, &format!("motor de voz: {e}"));
                break Err(Error::nuevo(format!("No se pudo generar la voz: {e}.")));
            }
        };
        *guardado = Some(p);
        drop(guardado);
        let (proceso, usos) = (self.proceso.clone(), self.usos.clone());
        let marca = usos.load(Ordering::SeqCst);
        tokio::spawn(async move {
            tokio::time::sleep(REPOSO).await;
            let mut p = proceso.lock().await;
            if usos.load(Ordering::SeqCst) == marca {
                *p = None;
            }
        });
        fin
    }
}

/// Carpeta donde está descomprimido el modelo de voz.
pub(crate) fn carpeta_modelo(rutas: &Rutas, modelo: &Modelo) -> Resultado<PathBuf> {
    modelo
        .archivos
        .iter()
        .find(|a| a.rol == "paquete")
        .map(|a| carpeta_de_paquete(&rutas.archivo_modelo(a)))
        .ok_or_else(|| Error::nuevo("Esa IA de voz no se sabe usar todavía."))
}

/// `sid-3` -> 3. Vacío es la primera voz.
pub fn sid(voz: Option<&str>) -> Option<u32> {
    match voz.filter(|v| !v.is_empty()) {
        None => Some(0),
        Some(v) => v.strip_prefix("sid-")?.parse().ok().filter(|n| *n < VOCES),
    }
}

/// El nombre con el que se ve una voz del modelo.
pub(crate) fn nombre_voz(sid: u32) -> String {
    format!("Voz {}", sid + 1)
}

/// `femenina` o `masculina`, medido por el tono (ver `tests/reales.rs`).
pub(crate) fn tono(sid: u32) -> &'static str {
    if sid < 5 {
        "femenina"
    } else {
        "masculina"
    }
}

/// Lo que no es una voz de un modelo es una voz copiada.
pub fn es_clonada(voz: &str) -> bool {
    !voz.starts_with(pocket::PREFIJO_ID) && sid(Some(voz)).is_none()
}

/// La voz vacía es Lola si Pocket habla el idioma; si no, la primera de Supertonic.
pub(crate) fn resolver<'a>(env: &Entorno, voz: &'a str, idioma: &str) -> &'a str {
    if !voz.is_empty() {
        voz
    } else if pocket::modelo_del_idioma(&env.catalogo, idioma).is_some() {
        pocket::POR_DEFECTO
    } else {
        "sid-0"
    }
}

pub(crate) fn nombre_idioma(idioma: &str) -> &'static str {
    match idioma {
        "es" => "español",
        "en" => "inglés",
        "pt" => "portugués",
        "fr" => "francés",
        "de" => "alemán",
        "it" => "italiano",
        "ja" => "japonés",
        "ko" => "coreano",
        "zh" => "chino",
        "ru" => "ruso",
        "ar" => "árabe",
        "hi" => "hindi",
        "tr" => "turco",
        "nl" => "neerlandés",
        "pl" => "polaco",
        _ => "ese idioma",
    }
}

/// Quién narra con una voz que viene de un modelo, ya comprobado.
pub(crate) enum DelModelo<'a> {
    Pocket(pocket::Lista),
    Supertonic { sid: u32, modelo: &'a Modelo },
}

impl DelModelo<'_> {
    pub(crate) fn modelo_id(&self) -> &str {
        match self {
            DelModelo::Pocket(l) => &l.modelo_id,
            DelModelo::Supertonic { modelo, .. } => &modelo.id,
        }
    }
}

/// El motor y el modelo salen de la voz y el idioma. `pedido` solo cuenta para
/// Supertonic y si de verdad es un modelo suyo. `voz` ya viene [resuelta](resolver).
pub(crate) fn preparar<'a>(
    env: &'a Entorno,
    voz: &str,
    idioma: &str,
    pedido: Option<&str>,
) -> Resultado<DelModelo<'a>> {
    if voz.starts_with(pocket::PREFIJO_ID) {
        return pocket::preparar(env, voz, idioma).map(DelModelo::Pocket);
    }
    let sid = sid(Some(voz)).ok_or_else(|| Error::nuevo("Esa voz ya no existe."))?;
    let pedido = pedido.filter(|id| env.catalogo.modelo(id).is_none_or(|m| m.motor == SHERPA));
    let modelo = env
        .modelo_que(Apartado::Voz, pedido, |m| m.motor == SHERPA)
        .map_err(|_| {
            Error::nuevo(if pocket::modelo_del_idioma(&env.catalogo, idioma).is_some() {
                "Falta descargar Supertonic 3, que es la IA de esa voz.".to_string()
            } else {
                format!("Falta descargar las voces en {}.", nombre_idioma(idioma))
            })
        })?;
    if !modelo.idiomas.is_empty() && !modelo.idiomas.iter().any(|i| i == idioma) {
        return Err(Error::nuevo("Esa voz no habla ese idioma. Elige otro."));
    }
    Ok(DelModelo::Supertonic { sid, modelo })
}

pub fn revisar_texto(texto: &str) -> Resultado<()> {
    if texto.trim().is_empty() {
        return Err(Error::nuevo("Escribe un texto antes de generar la voz."));
    }
    if texto.chars().count() > LIMITE {
        return Err(Error::nuevo(
            "El texto es demasiado largo: el máximo son 20 000 caracteres.",
        ));
    }
    Ok(())
}

pub async fn hablar(env: Entorno, p: Peticion, ctx: Contexto) -> Resultado<ResultadoTrabajo> {
    revisar_texto(&p.texto)?;
    // Lo que no es una voz de un modelo es una voz guardada por el usuario.
    if p.voz.as_deref().is_some_and(es_clonada) {
        return super::clonar::hablar(env, p, ctx).await;
    }
    let idioma = p.idioma.unwrap_or_else(|| "es".to_string());
    let voz = resolver(&env, p.voz.as_deref().unwrap_or_default(), &idioma).to_string();
    let lista = preparar(&env, &voz, &idioma, p.modelo_id.as_deref())?;
    ctx.progreso(None, "Cargando la voz…");
    let temporal = Temporal::nueva(&env.rutas)?;
    let provisional = temporal.ruta().join("voz.wav");
    let velocidad = p.velocidad.unwrap_or(1.0).clamp(0.5, 2.0);
    let (voz, voz_nombre) = match &lista {
        DelModelo::Pocket(lista) => {
            pocket::narrar(&env, lista, &p.texto, velocidad, &provisional, &ctx, &mut |i, n| {
                ctx.progreso(
                    Some(i as f32 / n.max(1) as f32),
                    format!("Generando parte {} de {n}", i + 1),
                );
            })
            .await?;
            super::clonar::comprobar_audio(&provisional)?;
            let nombre = pocket::buscar(&voz).map_or_else(String::new, |v| v.nombre.to_string());
            (voz, nombre)
        }
        DelModelo::Supertonic { sid, modelo } => {
            let sid = *sid;
            let pedido = Pedido {
                modelo: carpeta_modelo(&env.rutas, modelo)?,
                idioma: idioma.clone(),
                sid,
                velocidad,
                pasos: 8,
                grupos: vec![Grupo {
                    partes: trozos(&p.texto, 260),
                    salida: provisional.clone(),
                }],
            };
            env.voz
                .sintetizar(&pedido, &env.rutas, &ctx, &mut |i, n| {
                    ctx.progreso(
                        Some(i as f32 / n.max(1) as f32),
                        format!("Generando frase {} de {n}", i + 1),
                    );
                })
                .await?;
            (format!("sid-{sid}"), nombre_voz(sid))
        }
    };
    let destino = nombre_libre(&env.rutas.salida("voz"), "voz", "wav");
    mover(&provisional, &destino)?;
    let datos = historial::Datos {
        texto: p.texto,
        idioma,
        voz,
        voz_nombre,
        velocidad,
        modelo_id: lista.modelo_id().to_string(),
    };
    historial::anotar(&env.rutas, &destino, &datos);
    Ok(resultado(vec![destino], None, Default::default(), Vec::new()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn parte_el_texto() {
        assert!(trozos("   \n ", 260).is_empty());
        let t = trozos("Hola.\n¿Qué tal? \"Bien\", gracias.", 260);
        assert_eq!(t, ["Hola. ¿Qué tal? \"Bien\", gracias."]);
        let largo = "Una frase con acentos: mañana, canción y corazón. ".repeat(400);
        let largo: String = largo.chars().take(20_000).collect();
        let t = trozos(&largo, 260);
        assert!(t.len() > 70 && t.iter().all(|p| p.chars().count() <= 260));
        assert_eq!(t.join(" "), largo.split_whitespace().collect::<Vec<_>>().join(" "));
        let seguido = "x".repeat(700);
        assert_eq!(trozos(&seguido, 260).concat(), seguido);
    }

    #[test]
    fn voces_y_texto() {
        assert_eq!(sid(None), Some(0));
        assert_eq!(sid(Some("sid-9")), Some(9));
        assert_eq!(sid(Some("sid-10")), None);
        assert_eq!(sid(Some("v123")), None);
        assert!(!es_clonada("") && !es_clonada("sid-3") && !es_clonada("pocket-lola"));
        assert!(es_clonada("v123") && es_clonada("sid-10"));
        assert!(revisar_texto(" ").is_err());
        assert!(revisar_texto(&"a".repeat(20_000)).is_ok());
        assert!(revisar_texto(&"a".repeat(20_001)).is_err());
    }
}
