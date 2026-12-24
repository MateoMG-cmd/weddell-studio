//! Audio o video a texto con whisper.cpp o, en AMD, Intel y Mac, con CrispASR:
//! su modo Whisper acepta los mismos argumentos y deja el mismo JSON.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{resultado, Entorno};
use crate::args;
use crate::catalogo::{Aceleracion, Apartado, Modelo};
use crate::medios::{ffmpeg, nombre_libre};
use crate::motores::{
    avisos_iniciales, comando, con_procesador, ejecutar, instalados, relativa,
    seguir_con_respaldo, Temporal,
};
use crate::trabajos::{Contexto, ResultadoTrabajo};
use crate::{Error, Resultado};

#[derive(Debug, Clone, Deserialize)]
pub struct Peticion {
    pub archivo: PathBuf,
    #[serde(default)]
    pub idioma: Option<String>,
    #[serde(default)]
    pub modelo_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segmento {
    /// Segundos.
    pub inicio: f64,
    pub fin: f64,
    pub texto: String,
}

pub struct Transcripcion {
    pub idioma: String,
    pub segmentos: Vec<Segmento>,
    pub avisos: Vec<String>,
}

/// Lo que escribe `whisper-cli -oj`.
pub(crate) fn leer_json(bytes: &[u8]) -> Resultado<(String, Vec<Segmento>)> {
    // Puede traer letras partidas entre segmentos: se lee sin exigir UTF-8.
    let v: serde_json::Value = serde_json::from_str(&String::from_utf8_lossy(bytes))?;
    let idioma = v["result"]["language"].as_str().unwrap_or("").to_string();
    let segmentos = v["transcription"]
        .as_array()
        .ok_or_else(|| Error::nuevo("La transcripción salió vacía."))?
        .iter()
        .filter_map(|s| {
            let texto = s["text"].as_str()?.trim().to_string();
            (!texto.is_empty()).then_some(Segmento {
                inicio: s["offsets"]["from"].as_f64()? / 1000.0,
                fin: s["offsets"]["to"].as_f64()? / 1000.0,
                texto,
            })
        })
        .collect();
    Ok((idioma, segmentos))
}

fn marca_srt(t: f64) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02},{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

pub fn srt(segmentos: &[Segmento]) -> String {
    segmentos
        .iter()
        .enumerate()
        .map(|(i, s)| {
            format!(
                "{}\n{} --> {}\n{}\n",
                i + 1,
                marca_srt(s.inicio),
                marca_srt(s.fin),
                s.texto
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `whisper_print_progress_callback: progress =  15%`
fn avance(linea: &str) -> Option<f32> {
    let resto = linea.split_once("progress =")?.1.trim().strip_suffix('%')?;
    resto.trim().parse::<f32>().ok().map(|p| p / 100.0)
}

/// Pasa el audio de `entrada` a texto. Sin idioma, lo detecta.
pub(crate) async fn reconocer(
    env: &Entorno,
    modelo: &Modelo,
    entrada: &Path,
    idioma: Option<&str>,
    ctx: &Contexto,
) -> Resultado<Transcripcion> {
    if !entrada.is_file() {
        return Err(Error::nuevo("No se encuentra ese archivo."));
    }
    let principal = modelo
        .archivos
        .iter()
        .find(|a| a.rol == "modelo")
        .ok_or_else(|| Error::nuevo("A esa IA le falta su archivo principal."))?;
    let motores = con_procesador(instalados(
        &env.rutas,
        &env.catalogo,
        &modelo.motor,
        &env.equipo,
    ));
    if motores.is_empty() {
        return Err(Error::nuevo("Falta el motor de transcripción. Vuelve a descargar la IA."));
    }
    let temporal = Temporal::nueva(&env.rutas)?;
    let carpeta = temporal.ruta();
    ctx.progreso(None, "Preparando el audio…");
    ffmpeg(
        &env.ffmpeg()?,
        &args!["-i", entrada, "-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", carpeta.join("audio.wav")],
        &env.rutas,
        ctx,
    )
    .await?;

    let ruta_modelo = relativa(carpeta, &env.rutas.archivo_modelo(principal));
    let mut avisos = avisos_iniciales(&env.equipo);
    for (i, motor) in motores.iter().enumerate() {
        ctx.progreso(None, "Cargando la IA…");
        let mut c = comando(&motor.programa);
        c.current_dir(carpeta)
            .arg("-m")
            .arg(&ruta_modelo)
            .args(["-f", "audio.wav", "-l", idioma.filter(|i| !i.is_empty()).unwrap_or("auto")])
            .args(["-oj", "-of", "salida", "-pp"]);
        if motor.aceleracion == Aceleracion::Cpu {
            c.arg("-ng");
        }
        let fin = ejecutar(c, "El transcriptor", &env.rutas, ctx, &mut |l| {
            if let Some(p) = avance(l) {
                ctx.progreso(Some(p), "Escuchando y escribiendo…");
            }
        })
        .await;
        match fin {
            Ok(()) => break,
            Err(e) => seguir_con_respaldo(e, i + 1 < motores.len(), &mut avisos, ctx)?,
        }
    }
    let json = std::fs::read(carpeta.join("salida.json"))
        .map_err(|_| Error::nuevo("El transcriptor no dejó ningún resultado."))?;
    let (idioma, segmentos) = leer_json(&json)?;
    if segmentos.is_empty() {
        return Err(Error::nuevo("No se escucha a nadie hablar en ese archivo."));
    }
    Ok(Transcripcion {
        idioma,
        segmentos,
        avisos,
    })
}

pub async fn transcribir(env: Entorno, p: Peticion, ctx: Contexto) -> Resultado<ResultadoTrabajo> {
    let modelo = env.modelo(Apartado::Transcribir, p.modelo_id.as_deref())?;
    let t = reconocer(&env, modelo, &p.archivo, p.idioma.as_deref(), &ctx).await?;
    let texto = t
        .segmentos
        .iter()
        .map(|s| s.texto.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let carpeta = env.rutas.salida("transcripciones");
    std::fs::create_dir_all(&carpeta)?;
    let txt = nombre_libre(&carpeta, "transcripcion", "txt");
    std::fs::write(&txt, &texto)?;
    let subtitulos = txt.with_extension("srt");
    std::fs::write(&subtitulos, srt(&t.segmentos))?;
    let mut datos = serde_json::Map::new();
    datos.insert("idioma".into(), t.idioma.into());
    datos.insert("segmentos".into(), serde_json::to_value(&t.segmentos)?);
    Ok(resultado(vec![txt, subtitulos], Some(texto), datos, t.avisos))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_la_salida_de_whisper_y_hace_srt() {
        let json = br#"{"result":{"language":"es"},"transcription":[
            {"offsets":{"from":0,"to":2500},"text":" Hola."},
            {"offsets":{"from":2500,"to":3661001},"text":" "},
            {"offsets":{"from":3661001,"to":3662000},"text":" Adi\u00f3s"}]}"#;
        let (idioma, s) = leer_json(json).unwrap();
        assert_eq!((idioma.as_str(), s.len()), ("es", 2));
        assert_eq!(
            srt(&s),
            "1\n00:00:00,000 --> 00:00:02,500\nHola.\n\n2\n01:01:01,001 --> 01:01:02,000\nAdiós\n"
        );
        assert_eq!(avance("whisper_print_progress_callback: progress =  15%"), Some(0.15));
        assert_eq!(avance("otra cosa"), None);
    }
}
