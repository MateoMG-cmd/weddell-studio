//! Doblar un video: transcribir, traducir por frase, narrar y colocar cada
//! frase en su momento.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::traducir::Traductor;
use super::transcribir::{reconocer, srt, Segmento};
use super::{clonar, pocket, resultado, voz, Entorno};
use crate::args;
use crate::catalogo::{Apartado, Modelo};
use crate::medios::{duracion, escribir_wav, ffmpeg, leer_wav, mover, nombre_libre};
use crate::motores::Temporal;
use crate::trabajos::{Contexto, ResultadoTrabajo};
use crate::{Error, Resultado};

#[derive(Debug, Clone, Deserialize)]
pub struct Peticion {
    pub video: PathBuf,
    pub idioma: String,
    #[serde(default)]
    pub voz: Option<String>,
    #[serde(default)]
    pub conservar_fondo: bool,
    #[serde(default)]
    pub modelo_id: Option<String>,
}

const MAX_VELOCIDAD: f64 = 1.6;

/// Cuánto hay que acelerar una frase para que quepa en su hueco.
fn velocidad(dura: f64, hueco: f64) -> Option<f64> {
    (hueco > 0.2 && dura > hueco * 1.02).then(|| (dura / hueco).min(MAX_VELOCIDAD))
}

/// Suma `frase` a la pista a partir del segundo `inicio`.
fn colocar(pista: &mut [f32], frase: &[f32], inicio: f64, frecuencia: u32) {
    let a = ((inicio.max(0.0) * f64::from(frecuencia)) as usize).min(pista.len());
    for (p, f) in pista[a..].iter_mut().zip(frase) {
        *p = (*p + f).clamp(-1.0, 1.0);
    }
}

/// Hueco de cada frase: hasta que empieza la siguiente.
fn hueco(segmentos: &[Segmento], i: usize, total: f64) -> f64 {
    let s = &segmentos[i];
    let fin = segmentos.get(i + 1).map_or(total, |n| n.inicio);
    fin.max(s.fin) - s.inicio
}

/// Narra cada frase a su propio WAV.
async fn narrar(
    env: &Entorno,
    p: &Peticion,
    textos: &[String],
    idioma_video: &str,
    carpeta: &Path,
    ctx: &Contexto,
) -> Resultado<(Vec<PathBuf>, bool)> {
    let salidas: Vec<PathBuf> = (0..textos.len())
        .map(|i| carpeta.join(format!("frase{i}.wav")))
        .collect();
    let elegida = p.voz.as_deref().unwrap_or_default();
    if voz::es_clonada(elegida) {
        let guardada = clonar::leer_voz(&env.rutas, elegida)?;
        clonar::narrar(env, p.modelo_id.as_deref(), &guardada, textos, &salidas, &p.idioma, ctx)
            .await?;
        return Ok((salidas, true));
    }
    // Sin voz elegida: la primera voz del modelo. La voz original del video
    // solo se copia cuando el usuario la guarda, con permiso, en Clonar voz.
    let _ = idioma_video;
    match voz::preparar(env, voz::resolver(env, elegida, &p.idioma), &p.idioma, None)? {
        voz::DelModelo::Pocket(lista) => {
            for (i, (texto, salida)) in textos.iter().zip(&salidas).enumerate() {
                ctx.progreso(
                    Some(0.5 + 0.35 * i as f32 / textos.len().max(1) as f32),
                    format!("Narrando frase {} de {}", i + 1, textos.len()),
                );
                pocket::narrar(env, &lista, texto, 1.0, salida, ctx, &mut |_, _| {}).await?;
            }
        }
        voz::DelModelo::Supertonic { sid, modelo } => {
            narrar_modelo(env, p, textos, &salidas, modelo, sid, ctx).await?;
        }
    }
    Ok((salidas, false))
}

async fn narrar_modelo(
    env: &Entorno,
    p: &Peticion,
    textos: &[String],
    salidas: &[PathBuf],
    modelo: &Modelo,
    sid: u32,
    ctx: &Contexto,
) -> Resultado<()> {
    let pedido = voz::Pedido {
        modelo: voz::carpeta_modelo(&env.rutas, modelo)?,
        idioma: p.idioma.clone(),
        sid,
        velocidad: 1.0,
        pasos: 8,
        grupos: textos
            .iter()
            .zip(salidas)
            .map(|(t, s)| voz::Grupo {
                partes: voz::trozos(t, 260),
                salida: s.clone(),
            })
            .collect(),
    };
    env.voz
        .sintetizar(&pedido, &env.rutas, ctx, &mut |i, n| {
            ctx.progreso(
                Some(0.5 + 0.35 * i as f32 / n.max(1) as f32),
                format!("Narrando frase {} de {n}", i + 1),
            );
        })
        .await
}

pub async fn doblar(env: Entorno, p: Peticion, ctx: Contexto) -> Resultado<ResultadoTrabajo> {
    if !p.video.is_file() {
        return Err(Error::nuevo("No se encuentra ese video."));
    }
    // Se comprueba todo antes de empezar, que esto tarda.
    let oido = env.modelo(Apartado::Transcribir, None)?;
    let programa = env.ffmpeg()?;
    let elegida = p.voz.as_deref().unwrap_or_default();
    if !voz::es_clonada(elegida) {
        voz::preparar(&env, voz::resolver(&env, elegida, &p.idioma), &p.idioma, None)?;
    }
    let total = duracion(&programa, &p.video).await?;

    ctx.progreso(Some(0.05), "Escuchando lo que se dice…");
    let t = reconocer(&env, oido, &p.video, None, None, &ctx).await?;
    let mut avisos = t.avisos;
    let originales: Vec<String> = t.segmentos.iter().map(|s| s.texto.clone()).collect();

    let textos = if t.idioma == p.idioma {
        originales.clone()
    } else {
        let modelo = env.modelo(Apartado::Traducir, None)?;
        let traductor = Traductor::arrancar(&env, modelo, &mut avisos, &ctx).await?;
        let mut textos = Vec::new();
        for (i, texto) in originales.iter().enumerate() {
            ctx.progreso(
                Some(0.3 + 0.2 * i as f32 / originales.len() as f32),
                format!("Traduciendo frase {} de {}", i + 1, originales.len()),
            );
            textos.push(traductor.traducir(texto, &p.idioma, &ctx).await?);
        }
        traductor.cerrar().await;
        textos
    };

    let temporal = Temporal::nueva(&env.rutas)?;
    let carpeta = temporal.ruta();
    let (frases, clonada) = narrar(&env, &p, &textos, &t.idioma, carpeta, &ctx).await?;

    ctx.progreso(Some(0.87), "Colocando cada frase en su momento…");
    let mut pista: Vec<f32> = Vec::new();
    let mut frecuencia = 0;
    for (i, frase) in frases.iter().enumerate() {
        let (mut muestras, f) = leer_wav(frase)?;
        if frecuencia == 0 {
            frecuencia = f;
            pista = vec![0.0; ((total + 1.0) * f64::from(f)) as usize];
        }
        let dura = muestras.len() as f64 / f64::from(f);
        if let Some(v) = velocidad(dura, hueco(&t.segmentos, i, total)) {
            let rapida = carpeta.join(format!("rapida{i}.wav"));
            ffmpeg(
                &programa,
                &args!["-i", frase, "-af", format!("atempo={v:.3}"), "-ar", f.to_string(), "-c:a", "pcm_s16le", &rapida],
                &env.rutas,
                &ctx,
            )
            .await?;
            muestras = leer_wav(&rapida)?.0;
        }
        colocar(&mut pista, &muestras, t.segmentos[i].inicio, frecuencia);
    }
    let narracion = carpeta.join("narracion.wav");
    escribir_wav(&narracion, &pista, frecuencia)?;

    ctx.progreso(Some(0.93), "Uniendo la voz nueva con el video…");
    let mut salida = None;
    // Si el video no admite ir en mp4 sin recodificar, se deja en mkv.
    for ext in ["mp4", "mkv"] {
        let provisional = carpeta.join(format!("doblado.{ext}"));
        let mut a = args!["-i", &p.video, "-i", &narracion];
        if p.conservar_fondo {
            a.extend(args![
                "-filter_complex",
                "[0:a]volume=0.12[f];[1:a][f]amix=inputs=2:duration=first:normalize=0[a]",
                "-map", "0:v", "-map", "[a]"
            ]);
        } else {
            a.extend(args!["-map", "0:v", "-map", "1:a"]);
        }
        a.extend(args!["-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-shortest", &provisional]);
        match ffmpeg(&programa, &a, &env.rutas, &ctx).await {
            Ok(()) => {
                salida = Some((provisional, ext));
                break;
            }
            Err(Error::Cancelado) => return Err(Error::Cancelado),
            // Un video sin audio no tiene fondo que conservar.
            Err(e) if ext == "mkv" => return Err(e),
            Err(_) => {}
        }
    }
    let (provisional, ext) = salida.ok_or_else(|| Error::nuevo("No se pudo crear el video."))?;
    let prefijo = if clonada {
        format!("voz-clonada-ia_doblaje_{}", p.idioma)
    } else {
        format!("doblaje_{}", p.idioma)
    };
    let destino = nombre_libre(&env.rutas.salida("doblajes"), &prefijo, ext);
    mover(&provisional, &destino)?;
    let traducidos: Vec<Segmento> = t
        .segmentos
        .iter()
        .zip(&textos)
        .map(|(s, t)| Segmento {
            texto: t.clone(),
            ..s.clone()
        })
        .collect();
    let subtitulos = destino.with_extension("srt");
    std::fs::write(&subtitulos, srt(&traducidos))?;
    let mut datos = serde_json::Map::new();
    if clonada {
        datos.insert("clonada".into(), true.into());
    }
    Ok(resultado(
        vec![destino, subtitulos],
        Some(textos.join("\n")),
        datos,
        avisos,
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn acelera_hasta_un_limite_y_coloca_en_su_sitio() {
        assert_eq!(velocidad(1.0, 2.0), None);
        assert_eq!(velocidad(3.0, 2.0), Some(1.5));
        assert_eq!(velocidad(10.0, 2.0), Some(1.6));
        assert_eq!(velocidad(1.0, 0.1), None);
        let mut pista = vec![0.0; 10];
        colocar(&mut pista, &[0.5, 0.5, 0.5], 0.8, 10);
        assert_eq!(&pista[7..], [0.0, 0.5, 0.5]);
        let s = |inicio, fin| Segmento { inicio, fin, texto: String::new() };
        let v = [s(1.0, 2.0), s(5.0, 6.0)];
        assert_eq!((hueco(&v, 0, 10.0), hueco(&v, 1, 10.0)), (4.0, 5.0));
    }
}
