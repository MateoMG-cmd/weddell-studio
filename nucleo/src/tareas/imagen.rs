//! Crear imágenes con sd-cli (stable-diffusion.cpp) o en la nube.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{resultado, Entorno};
use crate::args;
use crate::catalogo::{Aceleracion, Apartado, Modelo};
use crate::medios::{mover, nombre_libre};
use crate::motores::{
    avisos_iniciales, comando, ejecutar, instalados, relativa, seguir_con_respaldo, Temporal,
};
use crate::trabajos::{Contexto, ResultadoTrabajo};
use crate::{Error, Resultado};

#[derive(Debug, Clone, Deserialize)]
pub struct Peticion {
    pub texto: String,
    #[serde(default)]
    pub estilo: String,
    pub ancho: u32,
    pub alto: u32,
    #[serde(default)]
    pub pasos: Option<u32>,
    #[serde(default)]
    pub semilla: Option<i64>,
    #[serde(default)]
    pub donde: Option<String>,
    #[serde(default)]
    pub modelo_id: Option<String>,
}

/// Lo que se añade a la descripción según el estilo.
pub fn estilo(nombre: &str) -> &'static str {
    match nombre {
        "Foto realista" => ", photorealistic, natural light, 50mm lens, high detail, sharp focus",
        "Cine" | "Cinematográfico" => {
            ", cinematic still, dramatic lighting, anamorphic, film grain, color graded"
        }
        "Ilustración" => ", detailed digital illustration, clean lines, rich colors",
        "Anime" => ", anime style, cel shading, clean line art, vibrant colors",
        "3D" => ", 3d render, soft global illumination, detailed materials",
        _ => "",
    }
}

/// Múltiplos de 64; los modelos de 512 píxeles se escalan desde 1024.
pub(crate) fn medidas(ancho: u32, alto: u32, base: u32) -> (u32, u32) {
    let ajustar = |v: u32| {
        let v = v.clamp(256, 2048);
        let v = if base == 512 { v / 2 } else { v };
        ((v + 32) / 64 * 64).max(64)
    };
    (ajustar(ancho), ajustar(alto))
}

/// Las opciones que señalan cada archivo del modelo.
pub(crate) fn archivos_del_modelo(env: &Entorno, modelo: &Modelo, carpeta: &Path) -> Vec<OsString> {
    let mut a = Vec::new();
    for archivo in &modelo.archivos {
        let bandera = match archivo.rol.as_str() {
            "modelo" => "-m",
            "difusion" => "--diffusion-model",
            "vae" => "--vae",
            "texto" => "--llm",
            "t5" => "--t5xxl",
            "clip_l" => "--clip_l",
            "lora" => "--lora-model-dir",
            _ => continue,
        };
        let mut ruta = relativa(carpeta, &env.rutas.archivo_modelo(archivo));
        if archivo.rol == "lora" {
            ruta.pop();
        }
        a.extend(args![bandera, ruta]);
    }
    a
}

/// `| 2/4 - 59.37s/it`: el paso que lleva. Ignora las barras de carga (MB/s)
/// y las que no tienen el total de pasos pedido.
fn leer_paso(linea: &str, total: u32) -> Option<u32> {
    let resto = linea.rsplit_once('|')?.1.trim();
    let (cuenta, velocidad) = resto.split_once(" - ")?;
    let (paso, de) = cuenta.trim().split_once('/')?;
    let unidad = velocidad.split_whitespace().next()?;
    let por_paso = unidad.ends_with("s/it") || unidad.ends_with("it/s");
    (por_paso && de.parse() == Ok(total)).then(|| paso.parse().ok())?
}

/// Lleva el progreso de sd-cli sin que retroceda.
pub(crate) struct Avance {
    total: u32,
    paso: u32,
    accion: &'static str,
}

impl Avance {
    pub(crate) fn nuevo(total: u32, accion: &'static str) -> Avance {
        Avance {
            total,
            paso: 0,
            accion,
        }
    }

    pub(crate) fn linea(&mut self, linea: &str) -> Option<(f32, String)> {
        // Tras el último paso vienen otras barras (VAE): ya no cuentan.
        if self.paso >= self.total {
            return None;
        }
        let paso = leer_paso(linea, self.total).filter(|p| *p > self.paso)?;
        self.paso = paso;
        let fraccion = 0.1 + 0.8 * paso as f32 / self.total as f32;
        Some(if paso >= self.total {
            (fraccion, "Dando los últimos detalles".to_string())
        } else {
            (fraccion, format!("{}, paso {paso} de {}", self.accion, self.total))
        })
    }
}

/// Lanza sd-cli en `carpeta`; si la tarjeta falla, repite con el procesador.
pub(crate) async fn sd(
    env: &Entorno,
    modelo: &Modelo,
    carpeta: &Path,
    args: &[OsString],
    pasos: u32,
    accion: &'static str,
    ctx: &Contexto,
) -> Resultado<Vec<String>> {
    let motores = instalados(&env.rutas, &env.catalogo, &modelo.motor, &env.equipo);
    if motores.is_empty() {
        return Err(Error::nuevo("Falta el motor de imagen. Vuelve a descargar la IA."));
    }
    let mut avisos = avisos_iniciales(&env.equipo);
    for (i, motor) in motores.iter().enumerate() {
        ctx.progreso(None, "Cargando la IA");
        let mut c = comando(&motor.programa);
        c.current_dir(carpeta).args(args);
        if motor.aceleracion != Aceleracion::Cpu {
            c.arg("--offload-to-cpu");
        }
        c.args(["--vae-tiling", "-v"]);
        let mut avance = Avance::nuevo(pasos, accion);
        let fin = ejecutar(c, "El motor de imagen", &env.rutas, ctx, &mut |l| {
            if let Some((f, m)) = avance.linea(l) {
                ctx.progreso(Some(f), m);
            }
        })
        .await;
        match fin {
            Ok(()) => break,
            Err(e) => seguir_con_respaldo(e, i + 1 < motores.len(), &mut avisos, ctx)?,
        }
    }
    Ok(avisos)
}

pub(crate) fn numero(modelo: &Modelo, clave: &str) -> Option<f64> {
    modelo.opciones.get(clave).and_then(|v| v.as_f64())
}

pub(crate) fn texto_de<'a>(modelo: &'a Modelo, clave: &str) -> Option<&'a str> {
    modelo.opciones.get(clave).and_then(|v| v.as_str())
}

/// El modelo local, o un error que propone la nube (nunca se manda nada solo).
pub(crate) fn modelo_local<'a>(
    env: &'a Entorno,
    apartado: Apartado,
    pedido: Option<&str>,
) -> Resultado<&'a Modelo> {
    env.modelo(apartado, pedido).map_err(|e| {
        Error::nuevo(format!(
            "{e} Si prefieres no descargar nada, elige «En la nube» en esta pantalla: lo que escribas se enviará a Hugging Face."
        ))
    })
}

pub(crate) fn semilla(pedida: Option<i64>) -> i64 {
    pedida.filter(|s| *s >= 0).unwrap_or_else(|| {
        let a = u64::from_str_radix(&crate::motores::clave_aleatoria()[..8], 16).unwrap_or(42);
        (a % i32::MAX as u64) as i64
    })
}

pub async fn crear(env: Entorno, p: Peticion, ctx: Contexto) -> Resultado<ResultadoTrabajo> {
    let texto = p.texto.trim();
    if texto.is_empty() {
        return Err(Error::nuevo("Describe la imagen que quieres."));
    }
    let completo = format!("{texto}{}", estilo(&p.estilo));
    let semilla = semilla(p.semilla);
    let salida = env.rutas.salida("imagenes");
    let mut datos = serde_json::Map::new();
    datos.insert("semilla".into(), semilla.into());

    if p.donde.as_deref() == Some("nube") {
        datos.insert("donde".into(), "nube".into());
        let destino = env
            .nube
            .imagen(&completo, semilla, p.ancho, p.alto, &salida, &ctx)
            .await?;
        return Ok(resultado(vec![destino], None, datos, Vec::new()));
    }

    let modelo = modelo_local(&env, Apartado::Imagen, p.modelo_id.as_deref())?;
    let temporal = Temporal::nueva(&env.rutas)?;
    let carpeta = temporal.ruta();
    let base = numero(modelo, "tamano_base").unwrap_or(1024.0) as u32;
    let (ancho, alto) = medidas(p.ancho, p.alto, base);
    let pasos = p
        .pasos
        .filter(|p| *p > 0)
        .or_else(|| numero(modelo, "pasos").map(|p| p as u32))
        .unwrap_or(20)
        .min(100);
    let cfg = numero(modelo, "cfg").unwrap_or(7.0);
    let mut descripcion = completo;
    if let Some(lora) = texto_de(modelo, "lora") {
        descripcion = format!("{descripcion}<lora:{lora}:1>");
    }
    let mut a = args!["-M", "img_gen"];
    a.extend(archivos_del_modelo(&env, modelo, carpeta));
    a.extend(args![
        "-p",
        descripcion,
        "-o",
        "salida.png",
        "-W",
        ancho.to_string(),
        "-H",
        alto.to_string(),
        "--steps",
        pasos.to_string(),
        "--cfg-scale",
        cfg.to_string(),
        "-s",
        semilla.to_string()
    ]);
    if let Some(s) = texto_de(modelo, "sampler") {
        a.extend(args!["--sampling-method", s]);
    }
    let avisos = sd(&env, modelo, carpeta, &a, pasos, "Dibujando", &ctx).await?;
    let provisional: PathBuf = carpeta.join("salida.png");
    if !provisional.is_file() {
        return Err(Error::nuevo("El motor terminó sin crear la imagen."));
    }
    let destino = nombre_libre(&salida, "imagen", "png");
    mover(&provisional, &destino)?;
    datos.insert("donde".into(), "pc".into());
    Ok(resultado(vec![destino], None, datos, avisos))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn medidas_y_estilos() {
        assert_eq!(medidas(1024, 1024, 1024), (1024, 1024));
        assert_eq!(medidas(1344, 768, 512), (704, 384));
        assert_eq!(medidas(1000, 10, 1024), (1024, 256));
        assert!(estilo("Foto realista").contains("photorealistic"));
        assert_eq!(estilo("Sin estilo"), "");
    }

    #[test]
    fn el_progreso_solo_cuenta_pasos_y_no_retrocede() {
        let mut a = Avance::nuevo(4, "Dibujando");
        assert!(a.linea("  |=====>    | 5/58 - 22.80MB/s").is_none());
        assert!(a.linea("  | 4/4 - 369MB/s").is_none());
        let (f, m) = a.linea("  |====>      | 1/4 - 59.37s/it - ETA 02:58").unwrap();
        assert_eq!(m, "Dibujando, paso 1 de 4");
        let (g, _) = a.linea("  |========>  | 2/4 - 1.50it/s").unwrap();
        assert!(g > f);
        assert!(a.linea("  | 1/4 - 38.86s/it").is_none());
        let (_, m) = a.linea("  | 4/4 - 38.86s/it").unwrap();
        assert_eq!(m, "Dando los últimos detalles");
        assert!(a.linea("  | 1/9 - 10.46s/it").is_none());
    }
}
