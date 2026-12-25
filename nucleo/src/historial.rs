//! Lo que se sabe de cada audio de Texto a voz (un JSON por WAV, fuera de
//! `salidas/`) y su copia en MP3. Todo se queda en el equipo.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::archivos::{self, dentro_de_salidas};
use crate::medios::{ffmpeg, mover};
use crate::motores::{registrar, Temporal};
use crate::rutas::{escribir_seguro, Rutas};
use crate::tareas::Entorno;
use crate::trabajos::Contexto;
use crate::{args, Error, Resultado};

/// Cómo se hizo un audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Datos {
    pub texto: String,
    pub idioma: String,
    pub voz: String,
    pub voz_nombre: String,
    pub velocidad: f32,
    /// El modelo que de verdad se usó.
    pub modelo_id: String,
}

/// Un audio del historial. Sin datos guardados, desde `texto` todo es nulo.
#[derive(Debug, Clone, Serialize)]
pub struct Audio {
    pub ruta: PathBuf,
    pub nombre: String,
    pub fecha: u64,
    pub bytes: u64,
    pub mp3: Option<PathBuf>,
    pub texto: Option<String>,
    pub idioma: Option<String>,
    pub voz: Option<String>,
    pub voz_nombre: Option<String>,
    pub velocidad: Option<f32>,
    pub modelo_id: Option<String>,
}

fn es_wav(ruta: &Path) -> bool {
    ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav"))
}

/// `historial/<nombre del wav>.json`
fn ficha(rutas: &Rutas, wav: &Path) -> Option<PathBuf> {
    let mut nombre = wav.file_name()?.to_os_string();
    nombre.push(".json");
    Some(rutas.base().join("historial").join(nombre))
}

fn guardar(rutas: &Rutas, wav: &Path, datos: &Datos) -> Resultado<()> {
    let destino = ficha(rutas, wav).ok_or_else(|| Error::nuevo("El audio no tiene nombre."))?;
    escribir_seguro(&destino, serde_json::to_string_pretty(datos)?.as_bytes())
}

/// Guarda los datos de un audio recién hecho. Si falla, el audio sigue valiendo.
pub(crate) fn anotar(rutas: &Rutas, wav: &Path, datos: &Datos) {
    if let Err(e) = guardar(rutas, wav, datos) {
        registrar(rutas, &format!("no se guardó el historial: {e}"));
    }
}

/// Quita los datos de un audio borrado.
pub(crate) fn olvidar(rutas: &Rutas, wav: &Path) {
    if let Some(f) = ficha(rutas, wav).filter(|_| es_wav(wav)) {
        let _ = std::fs::remove_file(f);
    }
}

/// Los WAV de `salidas/voz`, lo más nuevo primero.
pub fn listar(rutas: &Rutas) -> Resultado<Vec<Audio>> {
    let mut lista: Vec<Audio> = archivos::listar(rutas)?
        .into_iter()
        .filter(|a| a.tipo == "voz" && es_wav(&a.ruta))
        .map(|a| {
            let datos: Option<Datos> = ficha(rutas, &a.ruta)
                .and_then(|f| std::fs::read(f).ok())
                .and_then(|b| serde_json::from_slice(&b).ok());
            let mp3 = Some(a.ruta.with_extension("mp3")).filter(|r| r.is_file());
            let mut audio = Audio {
                ruta: a.ruta,
                nombre: a.nombre,
                fecha: a.fecha,
                bytes: a.bytes,
                mp3,
                texto: None,
                idioma: None,
                voz: None,
                voz_nombre: None,
                velocidad: None,
                modelo_id: None,
            };
            if let Some(d) = datos {
                audio.texto = Some(d.texto);
                audio.idioma = Some(d.idioma);
                audio.voz = Some(d.voz);
                audio.voz_nombre = Some(d.voz_nombre);
                audio.velocidad = Some(d.velocidad);
                audio.modelo_id = Some(d.modelo_id);
            }
            audio
        })
        .collect();
    // En el mismo segundo, `_2` es posterior al que no lleva número.
    lista.sort_by(|a, b| b.fecha.cmp(&a.fecha).then_with(|| b.nombre.cmp(&a.nombre)));
    Ok(lista)
}

/// Deja junto al WAV un MP3 con el mismo nombre. Si ya está, no lo rehace.
pub async fn guardar_mp3(env: &Entorno, ruta: &Path, ctx: &Contexto) -> Resultado<PathBuf> {
    let real = dentro_de_salidas(&env.rutas, ruta)?;
    if !real.is_file() || !es_wav(&real) {
        return Err(Error::nuevo("Solo se pueden pasar a MP3 los audios WAV."));
    }
    // La misma forma que dan `archivos()`: sin el `\\?\` de la ruta real.
    let salidas = env.rutas.salidas();
    let relativa = real
        .strip_prefix(salidas.canonicalize()?)
        .map_err(|_| Error::nuevo("No se encuentra ese audio."))?;
    let wav = salidas.join(relativa);
    let destino = wav.with_extension("mp3");
    if destino.is_file() {
        return Ok(destino);
    }
    let programa = env.ffmpeg()?;
    let temporal = Temporal::nueva(&env.rutas)?;
    let provisional = temporal.ruta().join("audio.mp3");
    // A 44 100 Hz: por debajo de 32 000 el MP3 no llega a 192 kbps.
    ffmpeg(
        &programa,
        &args!["-i", &wav, "-vn", "-ar", "44100", "-c:a", "libmp3lame", "-b:a", "192k", &provisional],
        &env.rutas,
        ctx,
    )
    .await?;
    mover(&provisional, &destino)?;
    Ok(destino)
}

#[cfg(test)]
mod pruebas {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

    fn audio(rutas: &Rutas, nombre: &str, segundos: u64) -> PathBuf {
        let r = rutas.salida("voz").join(nombre);
        std::fs::write(&r, b"abc").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&r)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(segundos))
            .unwrap();
        r
    }

    #[test]
    fn historial_ordenado_con_sus_datos() {
        let d = crate::pruebas::carpeta("historial de Begoña");
        let r = Rutas::nuevas(d.join("mis datos"));
        r.crear().unwrap();
        let viejo = audio(&r, "canción de año nuevo.wav", 1000);
        let medio = audio(&r, "voz_ñ.wav", 2000);
        let nuevo = audio(&r, "voz_ñ_2.wav", 2000);
        audio(&r, "suelto.mp3", 3000);
        let datos = Datos {
            texto: "¿Qué tal, señor Núñez?".into(),
            idioma: "es".into(),
            voz: "sid-3".into(),
            voz_nombre: "Voz 4".into(),
            velocidad: 1.25,
            modelo_id: "supertonic-3".into(),
        };
        anotar(&r, &viejo, &datos);
        anotar(&r, &nuevo, &datos);
        std::fs::write(ficha(&r, &medio).unwrap(), "{\"texto\":").unwrap();
        // Una ficha sin audio se ignora.
        anotar(&r, &r.salida("voz").join("ya no está.wav"), &datos);
        std::fs::write(viejo.with_extension("mp3"), b"mp3").unwrap();

        let lista = listar(&r).unwrap();
        let rutas: Vec<_> = lista.iter().map(|a| a.ruta.clone()).collect();
        assert_eq!(rutas, [nuevo.clone(), medio, viejo.clone()]);
        assert_eq!(lista[2].mp3, Some(viejo.with_extension("mp3")));
        assert_eq!((lista[2].fecha, lista[2].bytes), (1000, 3));
        assert_eq!(lista[0].mp3, None);
        assert_eq!(lista[0].texto.as_deref(), Some("¿Qué tal, señor Núñez?"));
        assert_eq!(lista[0].velocidad, Some(1.25));
        // Ficha dañada: los campos van nulos, no desaparecen.
        let json = serde_json::to_value(&lista[1]).unwrap();
        for campo in ["mp3", "texto", "idioma", "voz", "voz_nombre", "velocidad", "modelo_id"] {
            assert!(json.as_object().unwrap().get(campo).is_some_and(|v| v.is_null()), "{campo}");
        }

        archivos::borrar(&r, &viejo).unwrap();
        assert!(!ficha(&r, &viejo).unwrap().exists());
        assert!(viejo.with_extension("mp3").is_file(), "el MP3 se queda");
        assert!(ficha(&r, &nuevo).unwrap().is_file());
        assert_eq!(listar(&r).unwrap().len(), 2);
    }
}
