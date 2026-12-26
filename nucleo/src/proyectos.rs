//! Proyectos: textos largos narrados párrafo a párrafo. Cada uno vive en
//! `proyectos/<id>/`: `proyecto.json` y sus WAV en `audio/`.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::medios::mover;
use crate::rutas::{escribir_seguro, sin_prefijo, Rutas};
pub use crate::tareas::voz::es_clonada;
use crate::tareas::voz::trozos;
use crate::{Error, Resultado};

const MAX_LETRAS: usize = 200_000;
const MAX_PARRAFOS: usize = 2000;
const MAX_PARRAFO: usize = 3000;
const MAX_ARCHIVO: u64 = 2 * 1024 * 1024;
const OCUPADO: &str = "Este proyecto ya se está generando o exportando.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Audio {
    /// En `proyecto.json`, relativa a la carpeta; al devolverla, absoluta.
    pub ruta: PathBuf,
    pub segundos: f64,
    pub texto: String,
    pub voz: String,
    pub velocidad: f32,
    pub idioma: String,
    pub modelo_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parrafo {
    pub id: String,
    pub texto: String,
    pub voz: String,
    pub velocidad: f32,
    #[serde(default)]
    pub audio: Option<Audio>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proyecto {
    pub id: String,
    pub nombre: String,
    pub idioma: String,
    /// Segundos de silencio entre párrafos.
    pub pausa: f64,
    /// Segundos desde 1970.
    pub creado: u64,
    pub cambiado: u64,
    pub parrafos: Vec<Parrafo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Resumen {
    pub id: String,
    pub nombre: String,
    pub idioma: String,
    pub cambiado: u64,
    /// Párrafos con texto.
    pub parrafos: usize,
    pub listos: usize,
    /// Lo que duran los párrafos listos.
    pub segundos: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Nuevo {
    pub nombre: String,
    pub idioma: String,
    pub voz: String,
    #[serde(default)]
    pub velocidad: Option<f32>,
    pub texto: String,
}

/// Lo que manda la pantalla al guardar. El audio no viene: es del motor.
#[derive(Debug, Clone, Deserialize)]
pub struct Cambios {
    pub id: String,
    pub nombre: String,
    pub idioma: String,
    pub pausa: f64,
    pub parrafos: Vec<CambioParrafo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CambioParrafo {
    pub id: String,
    pub texto: String,
    pub voz: String,
    pub velocidad: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct TextoLeido {
    pub nombre: String,
    pub texto: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoParrafo {
    Vacio,
    Falta,
    Cambio,
    Listo,
}

pub fn estado(p: &Parrafo, idioma: &str) -> EstadoParrafo {
    // Sin los espacios de los extremos: la pantalla compara igual.
    let texto = p.texto.trim();
    if texto.is_empty() {
        return EstadoParrafo::Vacio;
    }
    let Some(a) = &p.audio else {
        return EstadoParrafo::Falta;
    };
    let igual = a.texto == texto
        && a.voz == p.voz
        && a.idioma == idioma
        && (es_clonada(&p.voz) || (a.velocidad - p.velocidad).abs() < 0.001);
    if igual {
        EstadoParrafo::Listo
    } else {
        EstadoParrafo::Cambio
    }
}

/// Una línea en blanco siempre separa; un salto simple, solo si la línea cierra
/// una frase (si no, es texto cortado a mano).
pub fn separar(texto: &str) -> Vec<String> {
    let texto = texto.replace("\r\n", "\n").replace('\r', "\n");
    let mut parrafos = Vec::new();
    let mut actual = String::new();
    for linea in texto.split('\n').chain([""]) {
        let linea = linea.trim();
        if !linea.is_empty() {
            if !actual.is_empty() {
                actual.push(' ');
            }
            actual.push_str(linea);
        }
        let cierra = linea.is_empty()
            || linea.ends_with(['.', '!', '?', '…', ':', '»', '”', '"', ')']);
        if cierra && !actual.is_empty() {
            let entero = std::mem::take(&mut actual);
            if entero.chars().count() > MAX_PARRAFO {
                parrafos.extend(trozos(&entero, MAX_PARRAFO));
            } else {
                parrafos.push(entero);
            }
        }
    }
    parrafos
}

// ---------- disco ----------

/// Todo leer-modificar-escribir de un `proyecto.json` pasa por aquí.
static CANDADO: Mutex<()> = Mutex::new(());
/// Carpetas de los proyectos que se están generando o exportando.
static ACTIVOS: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Mutex::default);

fn candado() -> MutexGuard<'static, ()> {
    CANDADO.lock().unwrap_or_else(PoisonError::into_inner)
}

fn activos() -> MutexGuard<'static, HashSet<PathBuf>> {
    ACTIVOS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Mientras exista, nadie más genera, exporta ni borra ese proyecto.
pub struct Ocupado {
    id: String,
    carpeta: PathBuf,
}

impl Ocupado {
    pub fn id(&self) -> &str {
        &self.id
    }
}

impl Drop for Ocupado {
    fn drop(&mut self) {
        activos().remove(&self.carpeta);
    }
}

pub fn ocupar(rutas: &Rutas, id: &str) -> Resultado<Ocupado> {
    revisar_id(id)?;
    let carpeta = carpeta(rutas, id);
    if !activos().insert(carpeta.clone()) {
        return Err(Error::nuevo(OCUPADO));
    }
    Ok(Ocupado {
        id: id.to_string(),
        carpeta,
    })
}

fn id_valido(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn revisar_id(id: &str) -> Resultado<()> {
    if id_valido(id) {
        Ok(())
    } else {
        Err(Error::nuevo("Ese proyecto no existe."))
    }
}

fn carpeta(rutas: &Rutas, id: &str) -> PathBuf {
    rutas.proyectos().join(id)
}

/// Solo `audio/<nombre>.wav`: un JSON manipulado no puede señalar otra cosa.
fn audio_valido(ruta: &Path) -> bool {
    ruta.to_str()
        .and_then(|r| r.strip_prefix("audio/")?.strip_suffix(".wav"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

/// Tal como está en disco, con las rutas de audio relativas.
fn leer_json(rutas: &Rutas, id: &str) -> Resultado<Proyecto> {
    revisar_id(id)?;
    let texto = std::fs::read(carpeta(rutas, id).join("proyecto.json"))
        .map_err(|_| Error::nuevo("Ese proyecto no existe."))?;
    let mut p: Proyecto = serde_json::from_slice(&texto)
        .map_err(|_| Error::nuevo("Ese proyecto está dañado y no se puede abrir."))?;
    p.id = id.to_string();
    for x in &mut p.parrafos {
        if x.audio.as_ref().is_some_and(|a| !audio_valido(&a.ruta)) {
            x.audio = None;
        }
    }
    Ok(p)
}

fn escribir(rutas: &Rutas, p: &Proyecto) -> Resultado<()> {
    let destino = carpeta(rutas, &p.id).join("proyecto.json");
    escribir_seguro(&destino, serde_json::to_string_pretty(p)?.as_bytes())
}

fn absoluta(carpeta: &Path, relativa: &Path) -> PathBuf {
    let mut ruta = carpeta.to_path_buf();
    ruta.extend(relativa.components());
    sin_prefijo(ruta)
}

/// Quita los audios cuyo WAV ya no está; dice si quitó alguno.
fn quitar_perdidos(carpeta: &Path, p: &mut Proyecto) -> bool {
    let mut quitado = false;
    for x in &mut p.parrafos {
        if x.audio.as_ref().is_some_and(|a| !absoluta(carpeta, &a.ruta).is_file()) {
            x.audio = None;
            quitado = true;
        }
    }
    quitado
}

/// Como sale hacia la pantalla.
fn componer(rutas: &Rutas, mut p: Proyecto) -> Proyecto {
    let carpeta = carpeta(rutas, &p.id);
    quitar_perdidos(&carpeta, &mut p);
    for a in p.parrafos.iter_mut().filter_map(|x| x.audio.as_mut()) {
        a.ruta = absoluta(&carpeta, &a.ruta);
    }
    p
}

fn ahora() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs())
}

// ---------- revisar lo que llega ----------

fn revisar_nombre(nombre: &str) -> String {
    let limpio: String = nombre.chars().filter(|c| !c.is_control()).collect();
    let corto: String = limpio.trim().chars().take(100).collect();
    if corto.is_empty() {
        "Proyecto sin nombre".to_string()
    } else {
        corto
    }
}

fn revisar_idioma(idioma: &str) -> Resultado<()> {
    let bien = (1..=12).contains(&idioma.len())
        && idioma.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if bien {
        Ok(())
    } else {
        Err(Error::nuevo("Ese idioma no se reconoce."))
    }
}

fn revisar_voz(voz: &str) -> Resultado<()> {
    let letra = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    if voz.len() < 80 && voz.bytes().all(letra) {
        Ok(())
    } else {
        Err(Error::nuevo("Esa voz no se reconoce."))
    }
}

fn revisar_velocidad(velocidad: f32) -> f32 {
    if velocidad.is_finite() {
        velocidad.clamp(0.7, 1.3)
    } else {
        1.0
    }
}

fn revisar_tamano<'a>(textos: impl ExactSizeIterator<Item = &'a str>) -> Resultado<()> {
    if textos.len() > MAX_PARRAFOS {
        return Err(Error::nuevo("Un proyecto admite hasta 2 000 párrafos."));
    }
    if textos.map(|t| t.chars().count()).sum::<usize>() > MAX_LETRAS {
        return Err(Error::nuevo(
            "El texto es demasiado largo: un proyecto admite hasta 200 000 letras.",
        ));
    }
    Ok(())
}

// ---------- las órdenes de la pantalla ----------

/// Lee sin tocar nada en disco.
pub fn leer(rutas: &Rutas, id: &str) -> Resultado<Proyecto> {
    let _candado = candado();
    Ok(componer(rutas, leer_json(rutas, id)?))
}

/// Lo último cambiado primero. Los proyectos dañados se saltan.
pub fn listar(rutas: &Rutas) -> Resultado<Vec<Resumen>> {
    let Ok(entradas) = std::fs::read_dir(rutas.proyectos()) else {
        return Ok(Vec::new());
    };
    let mut lista: Vec<Resumen> = entradas
        .flatten()
        .filter_map(|e| {
            let p = leer(rutas, e.file_name().to_str()?).ok()?;
            let mut r = Resumen {
                parrafos: 0,
                listos: 0,
                segundos: 0.0,
                id: p.id,
                nombre: p.nombre,
                idioma: p.idioma,
                cambiado: p.cambiado,
            };
            for x in &p.parrafos {
                let estado = estado(x, &r.idioma);
                r.parrafos += usize::from(estado != EstadoParrafo::Vacio);
                if estado == EstadoParrafo::Listo {
                    r.listos += 1;
                    r.segundos += x.audio.as_ref().map_or(0.0, |a| a.segundos);
                }
            }
            Some(r)
        })
        .collect();
    lista.sort_by(|a, b| b.cambiado.cmp(&a.cambiado).then_with(|| b.id.cmp(&a.id)));
    Ok(lista)
}

pub fn crear(rutas: &Rutas, n: Nuevo) -> Resultado<Proyecto> {
    static N: AtomicU64 = AtomicU64::new(0);
    revisar_idioma(&n.idioma)?;
    revisar_voz(&n.voz)?;
    let mut textos = separar(&n.texto);
    if textos.is_empty() {
        textos.push(String::new());
    }
    revisar_tamano(textos.iter().map(String::as_str))?;
    let velocidad = revisar_velocidad(n.velocidad.unwrap_or(1.0));
    let _candado = candado();
    std::fs::create_dir_all(rutas.proyectos())?;
    let id = loop {
        let milis = UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis());
        let id = format!("p{milis}-{}", N.fetch_add(1, Ordering::Relaxed));
        match std::fs::create_dir(carpeta(rutas, &id)) {
            Ok(()) => break id,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    };
    let p = Proyecto {
        id,
        nombre: revisar_nombre(&n.nombre),
        idioma: n.idioma,
        pausa: 0.6,
        creado: ahora(),
        cambiado: ahora(),
        parrafos: textos
            .into_iter()
            .enumerate()
            .map(|(i, texto)| Parrafo {
                id: format!("p{}", i + 1),
                texto,
                voz: n.voz.clone(),
                velocidad,
                audio: None,
            })
            .collect(),
    };
    escribir(rutas, &p)?;
    Ok(p)
}

/// Borra los WAV que ningún párrafo usa.
fn limpiar(carpeta: &Path, p: &Proyecto) {
    let usados: HashSet<PathBuf> = p
        .parrafos
        .iter()
        .filter_map(|x| Some(absoluta(carpeta, &x.audio.as_ref()?.ruta)))
        .collect();
    for entrada in std::fs::read_dir(carpeta.join("audio")).into_iter().flatten().flatten() {
        let ruta = sin_prefijo(entrada.path());
        if ruta.extension().is_some_and(|e| e == "wav") && !usados.contains(&ruta) {
            let _ = std::fs::remove_file(ruta);
        }
    }
}

pub fn abrir(rutas: &Rutas, id: &str) -> Resultado<Proyecto> {
    let _candado = candado();
    let mut p = leer_json(rutas, id)?;
    let carpeta = carpeta(rutas, id);
    if quitar_perdidos(&carpeta, &mut p) {
        escribir(rutas, &p)?;
    }
    {
        // Retenido mientras se limpia, para que no empiece un trabajo a medias.
        let activos = activos();
        if !activos.contains(&carpeta) {
            limpiar(&carpeta, &p);
        }
    }
    Ok(componer(rutas, p))
}

pub fn guardar(rutas: &Rutas, c: Cambios) -> Resultado<Proyecto> {
    revisar_id(&c.id)?;
    revisar_idioma(&c.idioma)?;
    revisar_tamano(c.parrafos.iter().map(|x| x.texto.as_str()))?;
    let mut vistos = HashSet::new();
    for x in &c.parrafos {
        if !id_valido(&x.id) || !vistos.insert(x.id.as_str()) {
            return Err(Error::nuevo("No se pudo guardar: hay un párrafo que no es válido."));
        }
        revisar_voz(&x.voz)?;
    }
    let _candado = candado();
    let antes = leer_json(rutas, &c.id)?;
    let mut audios: HashMap<&str, &Audio> = antes
        .parrafos
        .iter()
        .filter_map(|x| Some((x.id.as_str(), x.audio.as_ref()?)))
        .collect();
    let mut p = Proyecto {
        id: c.id,
        nombre: revisar_nombre(&c.nombre),
        idioma: c.idioma,
        pausa: if c.pausa.is_finite() { c.pausa.clamp(0.0, 3.0) } else { 0.6 },
        creado: antes.creado,
        cambiado: antes.cambiado,
        parrafos: c
            .parrafos
            .into_iter()
            .map(|x| Parrafo {
                audio: audios.remove(x.id.as_str()).cloned(),
                velocidad: revisar_velocidad(x.velocidad),
                id: x.id,
                texto: x.texto,
                voz: x.voz,
            })
            .collect(),
    };
    if p != antes {
        p.cambiado = ahora();
        escribir(rutas, &p)?;
    }
    Ok(componer(rutas, p))
}

pub fn borrar(rutas: &Rutas, id: &str) -> Resultado<()> {
    let ocupado = ocupar(rutas, id)?;
    let _candado = candado();
    if !ocupado.carpeta.join("proyecto.json").is_file() {
        return Err(Error::nuevo("Ese proyecto no existe."));
    }
    std::fs::remove_dir_all(&ocupado.carpeta)?;
    Ok(())
}

/// Pone en su párrafo un WAV recién hecho y borra el anterior. Si el párrafo ya
/// no existe, borra el nuevo y devuelve `false`.
pub(crate) fn poner_audio(
    rutas: &Rutas,
    id: &str,
    parrafo: &str,
    hecho: &Path,
    mut audio: Audio,
) -> Resultado<bool> {
    let _candado = candado();
    let mut p = leer_json(rutas, id)?;
    let Some(x) = p.parrafos.iter_mut().find(|x| x.id == parrafo) else {
        std::fs::remove_file(hecho)?;
        return Ok(false);
    };
    let carpeta = carpeta(rutas, id);
    // Siempre un número nuevo: la pantalla no debe sonar con un audio guardado.
    let ultimo = std::fs::read_dir(carpeta.join("audio"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let nombre = e.file_name().into_string().ok()?;
            let n = nombre.strip_prefix(parrafo)?.strip_prefix('-')?.strip_suffix(".wav")?;
            n.parse::<u32>().ok()
        })
        .max()
        .unwrap_or(0);
    audio.ruta = PathBuf::from(format!("audio/{parrafo}-{}.wav", ultimo + 1));
    let destino = absoluta(&carpeta, &audio.ruta);
    mover(hecho, &destino)?;
    let anterior = x.audio.replace(audio);
    p.cambiado = ahora();
    escribir(rutas, &p)?;
    if let Some(a) = anterior {
        let _ = std::fs::remove_file(absoluta(&carpeta, &a.ruta));
    }
    Ok(true)
}

// ---------- traer un texto ----------

/// Los bytes 0x80-0x9F de Windows-1252; el resto coincide con Latin-1.
const WINDOWS_1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

fn descifrar(b: &[u8]) -> String {
    let utf16 = |resto: &[u8], unir: fn([u8; 2]) -> u16| {
        let letras: Vec<u16> = resto.chunks_exact(2).map(|c| unir([c[0], c[1]])).collect();
        String::from_utf16_lossy(&letras)
    };
    match b {
        [0xFF, 0xFE, resto @ ..] => utf16(resto, u16::from_le_bytes),
        [0xFE, 0xFF, resto @ ..] => utf16(resto, u16::from_be_bytes),
        _ => {
            let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b);
            match std::str::from_utf8(b) {
                Ok(t) => t.to_string(),
                Err(_) => b
                    .iter()
                    .map(|&c| match c {
                        0x80..=0x9F => WINDOWS_1252[usize::from(c - 0x80)],
                        _ => char::from(c),
                    })
                    .collect(),
            }
        }
    }
}

pub fn leer_texto(ruta: &Path) -> Resultado<TextoLeido> {
    let admitido = ruta
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("txt") || e.eq_ignore_ascii_case("md"));
    if !admitido {
        return Err(Error::nuevo("Solo se pueden traer archivos de texto .txt o .md."));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(ruta)?
        .take(MAX_ARCHIVO + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_ARCHIVO {
        return Err(Error::nuevo("Ese archivo es demasiado grande: el máximo son 2 MB."));
    }
    Ok(TextoLeido {
        nombre: ruta
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        texto: descifrar(&bytes),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn rutas(nombre: &str) -> Rutas {
        let r = Rutas::nuevas(crate::pruebas::carpeta(nombre).join("mis datos ñ"));
        r.crear().unwrap();
        r
    }

    fn nuevo(r: &Rutas, texto: &str) -> Proyecto {
        let n = Nuevo {
            nombre: "Cuento".into(),
            idioma: "es".into(),
            voz: "sid-1".into(),
            velocidad: None,
            texto: texto.into(),
        };
        crear(r, n).unwrap()
    }

    fn cambios(p: &Proyecto) -> Cambios {
        Cambios {
            id: p.id.clone(),
            nombre: p.nombre.clone(),
            idioma: p.idioma.clone(),
            pausa: p.pausa,
            parrafos: p
                .parrafos
                .iter()
                .map(|x| CambioParrafo {
                    id: x.id.clone(),
                    texto: x.texto.clone(),
                    voz: x.voz.clone(),
                    velocidad: x.velocidad,
                })
                .collect(),
        }
    }

    /// Deja un audio como recién generado con lo que dice el párrafo ahora.
    fn generado(r: &Rutas, p: &Proyecto, i: usize) -> bool {
        let x = &p.parrafos[i];
        let hecho = r.base().join("hecho.wav");
        crate::medios::escribir_wav(&hecho, &[0.1; 8000], 8000).unwrap();
        let audio = Audio {
            ruta: PathBuf::new(),
            segundos: 1.0,
            texto: x.texto.trim().to_string(),
            voz: x.voz.clone(),
            velocidad: x.velocidad,
            idioma: p.idioma.clone(),
            modelo_id: "voz".into(),
        };
        poner_audio(r, &p.id, &x.id, &hecho, audio).unwrap()
    }

    fn estados(p: &Proyecto) -> Vec<EstadoParrafo> {
        p.parrafos.iter().map(|x| estado(x, &p.idioma)).collect()
    }

    #[test]
    fn separa_en_parrafos() {
        assert_eq!(separar("Uno\n\nDos\n \t\n\n\nTres"), ["Uno", "Dos", "Tres"]);
        // Cortado a mano: las líneas sin puntuación final se unen.
        assert_eq!(
            separar("Había una vez un\nrey que vivía\nmuy lejos.\nTenía tres hijas:\nAna."),
            ["Había una vez un rey que vivía muy lejos.", "Tenía tres hijas:", "Ana."]
        );
        assert_eq!(
            separar("—¿Vienes? —dijo ella.\r\n—Claro…\r\n«Ya»\r\nfin)\rotra\r\n"),
            ["—¿Vienes? —dijo ella.", "—Claro…", "«Ya»", "fin)", "otra"]
        );
        assert!(separar("  \r\n\n ").is_empty());
        let largo = "Una frase de prueba con su punto. ".repeat(300);
        let partes = separar(&largo);
        assert!(partes.len() >= 4, "{}", partes.len());
        assert!(partes.iter().all(|p| p.chars().count() <= 3000 && p.ends_with('.')));
        assert_eq!(partes.join(" "), largo.trim());
        assert_eq!(separar(&"ñ".repeat(7000)).concat(), "ñ".repeat(7000));
    }

    #[test]
    fn estado_de_cada_parrafo() {
        use EstadoParrafo::{Cambio, Falta, Listo, Vacio};
        let r = rutas("estados");
        let p = nuevo(&r, "Uno.\n\nDos.");
        assert_eq!(estados(&p), [Falta, Falta]);
        assert!(generado(&r, &p, 0));
        let p = abrir(&r, &p.id).unwrap();
        assert_eq!(estados(&p), [Listo, Falta]);
        let ruta = p.parrafos[0].audio.as_ref().unwrap().ruta.clone();
        assert!(ruta.is_absolute() && ruta.is_file());
        assert!(!ruta.to_string_lossy().starts_with(r"\\?\"));
        let json = std::fs::read_to_string(carpeta(&r, &p.id).join("proyecto.json")).unwrap();
        assert!(json.contains("\"audio/p1-1.wav\""), "{json}");

        let mut x = p.parrafos[0].clone();
        x.texto = "  Uno.  \n".into();
        assert_eq!(estado(&x, "es"), Listo, "los espacios sobrantes no cuentan");
        // Igual que la pantalla: solo sobran los de los extremos.
        x.texto = "Uno .".into();
        assert_eq!(estado(&x, "es"), Cambio);
        let mut doble = x.clone();
        doble.texto = "Uno.\nDos  más.".into();
        doble.audio.as_mut().unwrap().texto = doble.texto.clone();
        assert_eq!(estado(&doble, "es"), Listo);
        x.texto = "Uno!".into();
        assert_eq!(estado(&x, "es"), Cambio);
        x.texto = " ".into();
        assert_eq!(estado(&x, "es"), Vacio);
        let mut x = p.parrafos[0].clone();
        x.voz = "sid-2".into();
        assert_eq!(estado(&x, "es"), Cambio);
        let mut x = p.parrafos[0].clone();
        assert_eq!(estado(&x, "en"), Cambio);
        x.velocidad = 1.2;
        assert_eq!(estado(&x, "es"), Cambio);
        // Con voz clonada la velocidad no cuenta.
        x.voz = "v123".into();
        x.audio.as_mut().unwrap().voz = "v123".into();
        assert_eq!(estado(&x, "es"), Listo);
    }

    #[test]
    fn guardar_conserva_el_audio_y_valida() {
        let r = rutas("guardar");
        let p = nuevo(&r, "Uno.\n\nDos.");
        let viejo = cambios(&p);
        assert!(generado(&r, &p, 0));
        // El autoguardado llega con datos de antes del audio y no lo pisa.
        let mut c = viejo.clone();
        c.parrafos.swap(0, 1);
        c.parrafos[0].velocidad = 9.0;
        c.pausa = 9.0;
        c.nombre = "  ".into();
        let g = guardar(&r, c).unwrap();
        assert!(g.parrafos[0].audio.is_none() && g.parrafos[1].audio.is_some());
        assert_eq!((g.parrafos[0].velocidad, g.pausa), (1.3, 3.0));
        assert_eq!(g.nombre, "Proyecto sin nombre");

        for malo in ["", "../x", "a/b", "A", "ñ", "a.b", &"a".repeat(41)] {
            let mut c = viejo.clone();
            c.parrafos[0].id = malo.to_string();
            assert!(guardar(&r, c).is_err(), "{malo}");
            let mut c = viejo.clone();
            c.id = malo.to_string();
            assert!(guardar(&r, c).is_err(), "{malo}");
            assert!(abrir(&r, malo).is_err() && borrar(&r, malo).is_err(), "{malo}");
        }
        let mut c = viejo.clone();
        c.parrafos[1].id = c.parrafos[0].id.clone();
        assert!(guardar(&r, c).is_err(), "ids repetidos");
        let mut c = viejo.clone();
        c.parrafos[0].voz = "../voz".into();
        assert!(guardar(&r, c).is_err());
        let mut c = viejo.clone();
        c.parrafos[0].texto = "a".repeat(200_001);
        assert!(guardar(&r, c).is_err());
        let mut c = viejo.clone();
        c.parrafos = (0..2001)
            .map(|i| CambioParrafo { id: format!("n{i}"), ..viejo.parrafos[0].clone() })
            .collect();
        assert!(guardar(&r, c).is_err());
    }

    #[test]
    fn parrafo_borrado_mientras_se_generaba() {
        let r = rutas("borrado");
        let p = nuevo(&r, "Uno.\n\nDos.");
        let mut c = cambios(&p);
        c.parrafos.remove(1);
        guardar(&r, c).unwrap();
        assert!(!generado(&r, &p, 1));
        assert!(!r.base().join("hecho.wav").exists());
        assert!(!carpeta(&r, &p.id).join("audio").join("p2-1.wav").exists());
    }

    #[test]
    fn regenerar_reemplaza_y_abrir_limpia() {
        let r = rutas("limpieza");
        let p = nuevo(&r, "Uno.\n\nDos.");
        assert!(generado(&r, &p, 0) && generado(&r, &p, 1));
        assert!(generado(&r, &p, 0));
        let audios = carpeta(&r, &p.id).join("audio");
        assert!(audios.join("p1-2.wav").is_file() && !audios.join("p1-1.wav").exists());
        std::fs::remove_file(audios.join("p2-1.wav")).unwrap();
        std::fs::write(audios.join("suelto.wav"), b"x").unwrap();
        // Con un trabajo en marcha no se toca ningún WAV.
        let ocupado = ocupar(&r, &p.id).unwrap();
        let e = ocupar(&r, &p.id).err().unwrap().to_string();
        assert_eq!(e, "Este proyecto ya se está generando o exportando.");
        assert!(borrar(&r, &p.id).is_err());
        let q = abrir(&r, &p.id).unwrap();
        assert!(q.parrafos[1].audio.is_none() && audios.join("suelto.wav").is_file());
        drop(ocupado);
        abrir(&r, &p.id).unwrap();
        assert!(!audios.join("suelto.wav").exists() && audios.join("p1-2.wav").is_file());
        borrar(&r, &p.id).unwrap();
        assert!(!carpeta(&r, &p.id).exists());
    }

    #[test]
    fn uno_danado_no_impide_listar() {
        let r = rutas("lista");
        assert!(listar(&r).unwrap().is_empty());
        let vacio = nuevo(&r, "");
        assert_eq!((vacio.parrafos.len(), vacio.parrafos[0].texto.as_str()), (1, ""));
        let p = nuevo(&r, "Uno.\n\nDos.");
        assert!(generado(&r, &p, 0));
        let roto = carpeta(&r, "roto");
        std::fs::create_dir_all(&roto).unwrap();
        std::fs::write(roto.join("proyecto.json"), "{\"id\":").unwrap();
        std::fs::create_dir_all(carpeta(&r, "sin-json")).unwrap();
        let lista = listar(&r).unwrap();
        assert_eq!(lista.len(), 2);
        let x = lista.iter().find(|x| x.id == p.id).unwrap();
        assert_eq!((x.parrafos, x.listos, x.segundos), (2, 1, 1.0));
        assert!(abrir(&r, "roto").unwrap_err().to_string().contains("dañado"));
    }

    #[test]
    fn lee_textos_en_varias_codificaciones() {
        let d = crate::pruebas::carpeta("textos");
        let utf16 = |bom: [u8; 2], le: bool| {
            let mut v = bom.to_vec();
            for u in "Año — €".encode_utf16() {
                v.extend(if le { u.to_le_bytes() } else { u.to_be_bytes() });
            }
            v
        };
        let casos: [(&str, Vec<u8>); 5] = [
            ("a.txt", "Año — €".as_bytes().to_vec()),
            ("b.md", [b"\xEF\xBB\xBF".as_slice(), "Año — €".as_bytes()].concat()),
            ("c.TXT", utf16([0xFF, 0xFE], true)),
            ("d.txt", utf16([0xFE, 0xFF], false)),
            ("mi cuento ñ.txt", vec![b'A', 0xF1, b'o', b' ', 0x97, b' ', 0x80]),
        ];
        for (nombre, bytes) in casos {
            std::fs::write(d.join(nombre), bytes).unwrap();
            let t = leer_texto(&d.join(nombre)).unwrap();
            assert_eq!(t.texto, "Año — €", "{nombre}");
            assert_eq!(t.nombre, nombre.rsplit_once('.').unwrap().0);
        }
        std::fs::write(d.join("e.docx"), "x").unwrap();
        assert!(leer_texto(&d.join("e.docx")).is_err());
        std::fs::write(d.join("f.txt"), vec![b'a'; 2 * 1024 * 1024 + 1]).unwrap();
        assert!(leer_texto(&d.join("f.txt")).unwrap_err().to_string().contains("2 MB"));
        assert!(leer_texto(&d.join("no está.txt")).is_err());
    }
}
