//! Crear videos cortos con sd-cli o en la nube.

use std::path::PathBuf;

use serde::Deserialize;

use super::imagen::{archivos_del_modelo, medidas, modelo_local, numero, sd, semilla, texto_de};
use super::{resultado, Entorno};
use crate::args;
use crate::catalogo::Apartado;
use crate::medios::{codificador_mp4, ffmpeg, mover, nombre_libre};
use crate::motores::Temporal;
use crate::trabajos::{Contexto, ResultadoTrabajo};
use crate::{Error, Resultado};

#[derive(Debug, Clone, Deserialize)]
pub struct Peticion {
    #[serde(default)]
    pub imagen: Option<PathBuf>,
    #[serde(default)]
    pub texto: String,
    pub segundos: f32,
    #[serde(default)]
    pub donde: Option<String>,
    #[serde(default)]
    pub modelo_id: Option<String>,
}

/// Los modelos Wan piden 4k+1 cuadros.
fn cuadros(segundos: f32, fps: u32) -> u32 {
    let n = (segundos.clamp(1.0, 5.0) * fps as f32 - 1.0) / 4.0;
    n.round().max(1.0) as u32 * 4 + 1
}

pub async fn crear(env: Entorno, p: Peticion, ctx: Contexto) -> Resultado<ResultadoTrabajo> {
    let texto = p.texto.trim();
    let imagen = p.imagen.as_deref().filter(|i| !i.as_os_str().is_empty());
    if imagen.is_some_and(|i| !i.is_file()) {
        return Err(Error::nuevo("No se encuentra esa imagen."));
    }
    let salida = env.rutas.salida("videos");
    let mut datos = serde_json::Map::new();

    if p.donde.as_deref() == Some("nube") {
        let imagen = imagen
            .ok_or_else(|| Error::nuevo("En la nube el video sale de una imagen. Elige una."))?;
        datos.insert("donde".into(), "nube".into());
        let destino = env
            .nube
            .video(imagen, texto, p.segundos.clamp(1.0, 5.0), &salida, &ctx)
            .await?;
        return Ok(resultado(vec![destino], None, datos, Vec::new()));
    }

    if texto.is_empty() {
        return Err(Error::nuevo("Describe lo que debe pasar en el video."));
    }
    let modelo = modelo_local(&env, Apartado::Video, p.modelo_id.as_deref())?;
    let admite = modelo.opciones.get("imagen_inicial") != Some(&false.into());
    if imagen.is_some() && !admite {
        return Err(Error::nuevo(format!(
            "{} no admite imagen inicial. Quítala o usa otra IA.",
            modelo.nombre
        )));
    }
    let programa = env.ffmpeg()?;
    let temporal = Temporal::nueva(&env.rutas)?;
    let carpeta = temporal.ruta();
    let fps = numero(modelo, "fps").map_or(16, |f| f as u32);
    let pasos = numero(modelo, "pasos").map_or(20, |f| f as u32);
    let (ancho, alto) = medidas(
        numero(modelo, "ancho").map_or(832, |f| f as u32),
        numero(modelo, "alto").map_or(480, |f| f as u32),
        1024,
    );
    let semilla = semilla(None);
    let mut a = args!["-M", "vid_gen"];
    a.extend(archivos_del_modelo(&env, modelo, carpeta));
    a.extend(args![
        "-p",
        texto,
        "-o",
        "salida.avi",
        "-W",
        ancho.to_string(),
        "-H",
        alto.to_string(),
        "--steps",
        pasos.to_string(),
        "--cfg-scale",
        numero(modelo, "cfg").unwrap_or(5.0).to_string(),
        "--video-frames",
        cuadros(p.segundos, fps).to_string(),
        "--fps",
        fps.to_string(),
        "-s",
        semilla.to_string()
    ]);
    if let Some(s) = texto_de(modelo, "sampler") {
        a.extend(args!["--sampling-method", s]);
    }
    if let Some(f) = numero(modelo, "flow_shift") {
        a.extend(args!["--flow-shift", f.to_string()]);
    }
    if let Some(i) = imagen {
        ctx.progreso(None, "Preparando tu imagen…");
        let filtro =
            format!("scale={ancho}:{alto}:force_original_aspect_ratio=increase,crop={ancho}:{alto}");
        ffmpeg(
            &programa,
            &args!["-i", i, "-vf", filtro, "-frames:v", "1", carpeta.join("inicio.png")],
            &env.rutas,
            &ctx,
        )
        .await?;
        a.extend(args!["-i", "inicio.png"]);
    }
    let avisos = sd(&env, modelo, carpeta, &a, pasos, "Animando", &ctx).await?;
    let crudo = carpeta.join("salida.avi");
    if !crudo.is_file() {
        return Err(Error::nuevo("El motor terminó sin crear el video."));
    }
    ctx.progreso(Some(0.95), "Guardando el video…");
    let mp4 = carpeta.join("salida.mp4");
    let codificador = codificador_mp4(&programa).await;
    let mut a = args!["-i", &crudo, "-an", "-c:v", codificador, "-b:v", "6M", "-pix_fmt", "yuv420p"];
    if codificador == "h264_videotoolbox" {
        // Sin codificador en el chip (máquinas virtuales), que lo haga por programa.
        a.extend(args!["-allow_sw", "1"]);
    }
    a.push(mp4.clone().into());
    ffmpeg(
        &programa,
        &a,
        &env.rutas,
        &ctx,
    )
    .await?;
    let destino = nombre_libre(&salida, "video", "mp4");
    mover(&mp4, &destino)?;
    datos.insert("donde".into(), "pc".into());
    datos.insert("semilla".into(), semilla.into());
    Ok(resultado(vec![destino], None, datos, avisos))
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn cuadros_de_4k_mas_1() {
        for (s, fps) in [(2.0, 16), (3.0, 24), (5.0, 16), (0.0, 24)] {
            let n = super::cuadros(s, fps);
            assert_eq!(n % 4, 1, "{s} {fps}");
        }
        assert_eq!(super::cuadros(2.0, 16), 33);
    }
}
