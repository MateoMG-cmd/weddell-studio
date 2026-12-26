//! Voces copiadas de un audio (beta). Solo con permiso guardado junto a la voz;
//! la marca de agua de CrispASR queda siempre activa.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::voz::{nombre_voz, revisar_texto, tono, SHERPA, VOCES};
use super::{pocket, resultado, transcribir, Entorno};
use crate::args;
use crate::catalogo::{Aceleracion, Apartado, Modelo};
use crate::historial;
use crate::medios::{duracion, ffmpeg, leer_wav, mover, nombre_libre};
use crate::motores::{
    avisos_iniciales, clave_aleatoria, comando, con_procesador, instalados, puerto_libre, relativa, seguir_con_respaldo, Servidor,
    Temporal,
};
use crate::rutas::{escribir_seguro, Rutas};
use crate::trabajos::{Contexto, ResultadoTrabajo};
use crate::{Error, Resultado};

/// Con esto empiezan los audios hechos con una voz copiada.
pub const PREFIJO: &str = "voz-clonada-ia";
const CONSENTIMIENTO: &str =
    "La persona que guardó esta voz marcó que es su voz o que tiene permiso de su dueño.";

#[derive(Debug, Clone, Deserialize)]
pub struct PeticionVoz {
    pub nombre: String,
    pub audio: PathBuf,
    #[serde(default)]
    pub texto_ref: String,
    pub idioma: String,
    #[serde(default)]
    pub consentimiento: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VozGuardada {
    pub nombre: String,
    pub idioma: String,
    #[serde(default)]
    pub consentimiento: bool,
    #[serde(default)]
    pub fecha: u64,
    #[serde(skip)]
    pub id: String,
}

/// Una voz para elegir en la interfaz.
#[derive(Debug, Clone, Serialize)]
pub struct Voz {
    pub id: String,
    pub nombre: String,
    pub idioma: String,
    /// `modelo` o `clonada`.
    pub origen: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modelo_id: Option<String>,
    /// `femenina` o `masculina`; solo en las voces del modelo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tono: Option<&'static str>,
    /// Idioma -> modelo que la hace hablar; vacío en las clonadas.
    pub modelos: BTreeMap<String, String>,
}

fn id_valido(id: &str) -> bool {
    !id.is_empty() && id.len() < 80 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn archivo(rutas: &Rutas, id: &str, ext: &str) -> PathBuf {
    rutas.voces().join(format!("{id}.{ext}"))
}

/// Lee una voz guardada. Sin permiso guardado no se puede usar.
pub fn leer_voz(rutas: &Rutas, id: &str) -> Resultado<VozGuardada> {
    let no = || Error::nuevo("Esa voz ya no existe.");
    if !id_valido(id) || !archivo(rutas, id, "wav").is_file() {
        return Err(no());
    }
    let texto = std::fs::read_to_string(archivo(rutas, id, "json")).map_err(|_| no())?;
    let mut v: VozGuardada = serde_json::from_str(&texto)?;
    if !v.consentimiento {
        return Err(Error::nuevo(
            "Esa voz no tiene guardado el permiso de su dueño. Bórrala y vuelve a guardarla marcando la casilla.",
        ));
    }
    v.id = id.to_string();
    Ok(v)
}

/// El audio de referencia de una voz guardada que se puede usar.
pub(crate) fn audio_de(rutas: &Rutas, id: &str) -> Resultado<PathBuf> {
    leer_voz(rutas, id)?;
    Ok(archivo(rutas, id, "wav"))
}

fn guardadas(rutas: &Rutas) -> Vec<VozGuardada> {
    let mut lista: Vec<VozGuardada> = std::fs::read_dir(rutas.voces())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()? != "json" {
                return None;
            }
            leer_voz(rutas, p.file_stem()?.to_str()?).ok()
        })
        .collect();
    lista.sort_by(|a, b| a.fecha.cmp(&b.fecha).then_with(|| a.id.cmp(&b.id)));
    lista
}

/// Las voces de Pocket (Lola primero), las de Supertonic y las guardadas.
pub fn voces(env: &Entorno) -> Vec<Voz> {
    let de_voz = |motor: &'static str| {
        env.catalogo
            .modelos
            .iter()
            .filter(move |m| m.apartado == Apartado::Voz && m.motor == motor && !m.oculto)
    };
    let mut lista = Vec::new();
    for v in &pocket::VOCES {
        let modelos: BTreeMap<String, String> = de_voz(pocket::MOTOR)
            .filter(|m| pocket::archivo_de_voz(m, v).is_some())
            .flat_map(|m| m.idiomas.iter().map(|i| (i.clone(), m.id.clone())))
            .collect();
        // El español si lo tiene: es el idioma de la app.
        let Some((idioma, modelo)) = modelos.get_key_value("es").or_else(|| modelos.iter().next())
        else {
            continue;
        };
        lista.push(Voz {
            id: format!("{}{}", pocket::PREFIJO_ID, v.archivo),
            nombre: v.nombre.to_string(),
            idioma: idioma.clone(),
            origen: "modelo",
            modelo_id: Some(modelo.clone()),
            tono: v.tono,
            modelos,
        });
    }
    for m in de_voz(SHERPA) {
        let modelos: BTreeMap<String, String> = m
            .idiomas
            .iter()
            .filter(|i| pocket::modelo_del_idioma(&env.catalogo, i).is_none())
            .map(|i| (i.clone(), m.id.clone()))
            .collect();
        lista.extend((0..VOCES).map(|i| Voz {
            id: format!("sid-{i}"),
            nombre: nombre_voz(i),
            idioma: "es".into(),
            origen: "modelo",
            modelo_id: Some(m.id.clone()),
            tono: Some(tono(i)),
            modelos: modelos.clone(),
        }));
    }
    lista.extend(guardadas(&env.rutas).into_iter().map(|v| Voz {
        id: v.id,
        nombre: v.nombre,
        idioma: v.idioma,
        origen: "clonada",
        modelo_id: None,
        tono: None,
        modelos: BTreeMap::new(),
    }));
    lista
}

/// Quita de las favoritas las voces que ya no existen.
pub fn quitar_perdidas(env: &Entorno, favoritas: &mut Vec<String>) {
    let hay = voces(env);
    favoritas.retain(|f| hay.iter().any(|v| v.id == *f));
}

pub fn borrar_voz(rutas: &Rutas, id: &str) -> Resultado<()> {
    if !id_valido(id) || !archivo(rutas, id, "json").is_file() {
        return Err(Error::nuevo("Esa voz no se puede borrar."));
    }
    for ext in ["wav", "txt", "json"] {
        let r = archivo(rutas, id, ext);
        if r.is_file() {
            std::fs::remove_file(r)?;
        }
    }
    Ok(())
}

fn revisar_peticion(p: &PeticionVoz) -> Resultado<String> {
    if !p.consentimiento {
        return Err(Error::nuevo(
            "Para guardar una voz, confirma que es tuya o que tienes permiso de su dueño.",
        ));
    }
    let nombre = p.nombre.trim();
    if nombre.is_empty() || nombre.chars().count() > 60 || nombre.chars().any(char::is_control) {
        return Err(Error::nuevo("Ponle a la voz un nombre de hasta 60 letras."));
    }
    if !p.audio.is_file() {
        return Err(Error::nuevo("No se encuentra ese audio."));
    }
    Ok(nombre.to_string())
}

/// Convierte el audio a WAV mono de 24 000 Hz (lo que exige el motor) y lo
/// guarda con su texto y su permiso. Devuelve el identificador.
pub async fn guardar_voz(env: &Entorno, p: PeticionVoz, ctx: &Contexto) -> Resultado<String> {
    let nombre = revisar_peticion(&p)?;
    let programa = env.ffmpeg()?;
    let dura = duracion(&programa, &p.audio).await?;
    if !(4.9..=20.1).contains(&dura) {
        return Err(Error::nuevo(format!(
            "El audio debe durar entre 5 y 20 segundos (este dura {dura:.0})."
        )));
    }
    std::fs::create_dir_all(env.rutas.voces())?;
    let ahora = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    let id = format!("v{}", ahora.as_millis());
    let wav = archivo(&env.rutas, &id, "wav");
    let guardado = async {
        ffmpeg(
            &programa,
            &args!["-i", &p.audio, "-vn", "-ac", "1", "-ar", "24000", "-c:a", "pcm_s16le", &wav],
            &env.rutas,
            ctx,
        )
        .await?;
        let mut texto = p.texto_ref.trim().to_string();
        if texto.is_empty() {
            let Ok(oido) = env.modelo(Apartado::Transcribir, None) else {
                return Err(Error::nuevo(
                    "Escribe lo que dice el audio, o descarga una IA de Transcribir para que lo haga sola.",
                ));
            };
            let t = transcribir::reconocer(env, oido, &wav, Some(&p.idioma), None, ctx).await?;
            texto = t
                .segmentos
                .iter()
                .map(|s| s.texto.as_str())
                .collect::<Vec<_>>()
                .join(" ");
        }
        std::fs::write(archivo(&env.rutas, &id, "txt"), &texto)?;
        let datos = VozGuardada {
            nombre,
            idioma: p.idioma.clone(),
            consentimiento: true,
            fecha: ahora.as_secs(),
            id: id.clone(),
        };
        escribir_seguro(
            &archivo(&env.rutas, &id, "json"),
            serde_json::to_string_pretty(&datos)?.as_bytes(),
        )
    }
    .await;
    if let Err(e) = guardado {
        for ext in ["wav", "txt", "json"] {
            let _ = std::fs::remove_file(archivo(&env.rutas, &id, ext));
        }
        return Err(e);
    }
    Ok(id)
}

async fn arrancar(
    env: &Entorno,
    modelo: &Modelo,
    avisos: &mut Vec<String>,
    ctx: &Contexto,
) -> Resultado<Servidor> {
    let ruta = |rol: &str| {
        modelo
            .archivos
            .iter()
            .find(|a| a.rol == rol)
            .map(|a| relativa(&env.rutas.voces(), &env.rutas.archivo_modelo(a)))
            .ok_or_else(|| Error::nuevo("A esa IA de clonar le falta un archivo."))
    };
    let (hablador, codec) = (ruta("modelo")?, ruta("vae")?);
    let backend = modelo
        .opciones
        .get("backend")
        .and_then(|v| v.as_str())
        .unwrap_or("qwen3-tts");
    let motores = con_procesador(instalados(
        &env.rutas,
        &env.catalogo,
        &modelo.motor,
        &env.equipo,
    ));
    if motores.is_empty() {
        return Err(Error::nuevo("Falta el motor de clonar voz. Vuelve a descargar la IA."));
    }
    for (i, motor) in motores.iter().enumerate() {
        ctx.progreso(None, "Cargando la IA de clonar voz (puede tardar)…");
        let (puerto, clave) = (puerto_libre()?, clave_aleatoria());
        let mut c = comando(&motor.programa);
        c.current_dir(env.rutas.voces())
            .args(["--server", "--backend", backend, "-m"])
            .arg(&hablador)
            .arg("--codec-model")
            .arg(&codec)
            .args(["--voice-dir", ".", "--tts-max-input-chars", "25000"])
            .args(["--host", "127.0.0.1", "--port"])
            .arg(puerto.to_string())
            .arg("--api-keys")
            .arg(&clave);
        if motor.aceleracion == Aceleracion::Cpu {
            c.arg("-ng");
        }
        match Servidor::arrancar(c, puerto, clave, "El motor de clonar", &env.rutas, ctx).await {
            Ok(s) => return Ok(s),
            Err(e) => seguir_con_respaldo(e, i + 1 < motores.len(), avisos, ctx)?,
        }
    }
    Err(Error::nuevo("No se pudo arrancar el motor de clonar."))
}

async fn sintetizar(
    servidor: &Servidor,
    voz: &VozGuardada,
    ref_text: &str,
    texto: &str,
    idioma: &str,
    ctx: &Contexto,
) -> Resultado<Vec<u8>> {
    let pedido = json!({
        "input": texto,
        "voice": voz.id,
        "ref_text": ref_text,
        "consent_attestation": CONSENTIMIENTO,
        "language": idioma,
        "response_format": "wav",
    });
    let envio = async {
        let r = servidor
            .cliente
            .post(format!("{}/v1/audio/speech", servidor.base))
            .bearer_auth(&servidor.clave)
            .header("Content-Type", "application/json")
            .body(pedido.to_string())
            .timeout(Duration::from_secs(4 * 3600))
            .send()
            .await?;
        let estado = r.status();
        let cuerpo = r.bytes().await?;
        if !estado.is_success() {
            return Err(Error::nuevo(format!(
                "El motor de clonar respondió con el error {}.",
                estado.as_u16()
            )));
        }
        Ok(cuerpo.to_vec())
    };
    tokio::select! {
        _ = ctx.al_cancelar() => Err(Error::Cancelado),
        r = envio => r,
    }
}

/// El modelo de clonar que toca. El pedido desde Texto a voz es el de voz, no
/// el de clonar: en ese caso se ignora.
pub(crate) fn modelo_de_clonar<'a>(env: &'a Entorno, pedido: Option<&str>) -> Resultado<&'a Modelo> {
    let pedido = pedido.filter(|id| {
        env.catalogo
            .modelo(id)
            .is_some_and(|m| m.apartado == Apartado::Clonar)
    });
    env.modelo(Apartado::Clonar, pedido)
}

/// El motor de clonar abierto con una voz, para narrar varios textos seguidos.
pub(crate) struct Narrador<'a> {
    servidor: Servidor,
    voz: &'a VozGuardada,
    ref_text: String,
    pub avisos: Vec<String>,
}

impl<'a> Narrador<'a> {
    pub(crate) async fn abrir(
        env: &Entorno,
        modelo_id: Option<&str>,
        voz: &'a VozGuardada,
        ctx: &Contexto,
    ) -> Resultado<Narrador<'a>> {
        let modelo = modelo_de_clonar(env, modelo_id)?;
        let ref_text = std::fs::read_to_string(archivo(&env.rutas, &voz.id, "txt"))
            .map_err(|_| Error::nuevo("A esa voz le falta su texto. Vuelve a guardarla."))?;
        let mut avisos = avisos_iniciales(&env.equipo);
        let servidor = arrancar(env, modelo, &mut avisos, ctx).await?;
        Ok(Narrador {
            servidor,
            voz,
            ref_text,
            avisos,
        })
    }

    pub(crate) async fn narrar(
        &self,
        texto: &str,
        salida: &Path,
        idioma: &str,
        ctx: &Contexto,
    ) -> Resultado<()> {
        let wav = sintetizar(&self.servidor, self.voz, &self.ref_text, texto, idioma, ctx).await?;
        std::fs::write(salida, wav)?;
        Ok(())
    }

    /// Devuelve los avisos.
    pub(crate) async fn cerrar(self) -> Vec<String> {
        self.servidor.cerrar().await;
        self.avisos
    }
}

/// Narra cada texto a su WAV con una voz guardada. Devuelve los avisos.
pub(crate) async fn narrar(
    env: &Entorno,
    modelo_id: Option<&str>,
    voz: &VozGuardada,
    textos: &[String],
    salidas: &[PathBuf],
    idioma: &str,
    ctx: &Contexto,
) -> Resultado<Vec<String>> {
    let narrador = Narrador::abrir(env, modelo_id, voz, ctx).await?;
    for (i, (texto, salida)) in textos.iter().zip(salidas).enumerate() {
        ctx.progreso(
            (textos.len() > 1).then(|| i as f32 / textos.len() as f32),
            "Generando con la voz clonada (en el procesador es lento)…",
        );
        narrador.narrar(texto, salida, idioma, ctx).await?;
    }
    Ok(narrador.cerrar().await)
}

/// Comprueba que lo recibido es audio, sin tocarlo.
pub(crate) fn comprobar_audio(ruta: &Path) -> Resultado<()> {
    if leer_wav(ruta)?.0.is_empty() {
        return Err(Error::nuevo("El motor no generó audio."));
    }
    Ok(())
}

pub(crate) async fn hablar(
    env: Entorno,
    p: super::voz::Peticion,
    ctx: Contexto,
) -> Resultado<ResultadoTrabajo> {
    revisar_texto(&p.texto)?;
    let voz = leer_voz(&env.rutas, p.voz.as_deref().unwrap_or_default())?;
    let idioma = p.idioma.clone().unwrap_or_else(|| voz.idioma.clone());
    let modelo_id = modelo_de_clonar(&env, p.modelo_id.as_deref())?.id.clone();
    let temporal = Temporal::nueva(&env.rutas)?;
    let provisional = temporal.ruta().join("clon.wav");
    let avisos = narrar(
        &env,
        Some(&modelo_id),
        &voz,
        std::slice::from_ref(&p.texto),
        std::slice::from_ref(&provisional),
        &idioma,
        &ctx,
    )
    .await?;
    // La marca de agua va en el audio: se entrega tal cual salió del motor.
    comprobar_audio(&provisional)?;
    let destino = nombre_libre(&env.rutas.salida("voz"), PREFIJO, "wav");
    mover(&provisional, &destino)?;
    let ficha = historial::Datos {
        texto: p.texto,
        idioma,
        voz: voz.id,
        voz_nombre: voz.nombre,
        // El motor de clonar no cambia la velocidad.
        velocidad: 1.0,
        modelo_id,
    };
    historial::anotar(&env.rutas, &destino, &ficha);
    let mut datos = serde_json::Map::new();
    datos.insert("clonada".into(), true.into());
    Ok(resultado(vec![destino], None, datos, avisos))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn voz_en_disco(rutas: &Rutas, id: &str, consentimiento: &str) {
        std::fs::create_dir_all(rutas.voces()).unwrap();
        std::fs::write(archivo(rutas, id, "wav"), b"RIFF").unwrap();
        std::fs::write(
            archivo(rutas, id, "json"),
            format!(r#"{{"nombre":"Yo","idioma":"es"{consentimiento}}}"#),
        )
        .unwrap();
    }

    #[test]
    fn sin_permiso_guardado_no_se_clona() {
        let rutas = Rutas::nuevas(crate::pruebas::carpeta("voces"));
        voz_en_disco(&rutas, "v1", r#","consentimiento":true"#);
        voz_en_disco(&rutas, "v2", "");
        voz_en_disco(&rutas, "v3", r#","consentimiento":false"#);
        assert_eq!(leer_voz(&rutas, "v1").unwrap().id, "v1");
        for id in ["v2", "v3"] {
            let e = leer_voz(&rutas, id).unwrap_err().to_string();
            assert!(e.contains("permiso"), "{e}");
        }
        assert!(leer_voz(&rutas, "../v1").is_err());
        assert_eq!(guardadas(&rutas).len(), 1);
        borrar_voz(&rutas, "v2").unwrap();
        assert!(!archivo(&rutas, "v2", "wav").exists());

        let p = PeticionVoz {
            nombre: "Yo".into(),
            audio: archivo(&rutas, "v1", "wav"),
            texto_ref: String::new(),
            idioma: "es".into(),
            consentimiento: false,
        };
        assert!(revisar_peticion(&p).unwrap_err().to_string().contains("permiso"));
    }
}
