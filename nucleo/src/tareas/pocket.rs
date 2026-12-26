//! Las voces de Pocket TTS, con el programa oficial de Kyutai: un proceso por
//! trozo de texto, sin nada abierto después y sin salir nunca a internet.

use std::path::{Path, PathBuf};

use super::voz::trozos;
use super::Entorno;
use crate::catalogo::{Apartado, Catalogo, Modelo};
use crate::descargas::listo_para_usar;
use crate::medios::{cambiar_velocidad, escribir_wav, leer_wav};
use crate::motores::{comando, ejecutar, instalados, Temporal};
use crate::trabajos::Contexto;
use crate::{Error, Resultado};

/// El motor del catálogo.
pub const MOTOR: &str = "pocket";
/// Así empieza el id de sus voces: `pocket-lola`.
pub const PREFIJO_ID: &str = "pocket-";
/// La voz cuando no se elige ninguna.
pub const POR_DEFECTO: &str = "pocket-lola";
/// Letras por proceso; el programa parte por su cuenta lo que le llega.
const LETRAS: usize = 600;

pub struct VozPocket {
    /// El nombre del archivo de la voz; el id lleva delante [`PREFIJO_ID`].
    pub archivo: &'static str,
    pub nombre: &'static str,
    pub tono: Option<&'static str>,
}

const fn voz(archivo: &'static str, nombre: &'static str, tono: &'static str) -> VozPocket {
    let tono = if tono.is_empty() { None } else { Some(tono) };
    VozPocket {
        archivo,
        nombre,
        tono,
    }
}

const F: &str = "femenina";
const M: &str = "masculina";

/// En el orden en que se muestran.
pub const VOCES: [VozPocket; 21] = [
    voz("lola", "Lola", F),
    voz("giovanni", "Giovanni", M),
    voz("estelle", "Estelle", F),
    voz("alba", "Alba", ""),
    voz("anna", "Anna", F),
    voz("azelma", "Azelma", F),
    voz("charles", "Charles", M),
    voz("eponine", "Eponine", F),
    voz("eve", "Eve", F),
    voz("fantine", "Fantine", F),
    voz("george", "George", M),
    voz("jane", "Jane", F),
    voz("mary", "Mary", F),
    voz("michael", "Michael", M),
    voz("paul", "Paul", M),
    voz("vera", "Vera", F),
    voz("bill_boerst", "Bill", M),
    voz("caro_davy", "Caro", F),
    voz("peter_yearsley", "Peter", M),
    voz("stuart_bell", "Stuart", M),
    voz("marius", "Marius", ""),
];

/// Lo que cambia de un idioma a otro. Para añadir uno: su plantilla aquí y su
/// modelo (`pocket-xx`, con `idiomas: ["xx"]`) en el catálogo.
struct Idioma {
    codigo: &'static str,
    /// La configuración del modelo, con `{modelo}` y `{tokenizador}`.
    plantilla: &'static str,
}

const IDIOMAS: [Idioma; 1] = [Idioma {
    codigo: "es",
    plantilla: include_str!("pocket/es.yaml"),
}];

/// La voz de ese id, si es una de las de Pocket.
pub fn buscar(id: &str) -> Option<&'static VozPocket> {
    let archivo = id.strip_prefix(PREFIJO_ID)?;
    VOCES.iter().find(|v| v.archivo == archivo)
}

/// El modelo de Pocket del catálogo que habla ese idioma.
pub(crate) fn modelo_del_idioma<'a>(catalogo: &'a Catalogo, idioma: &str) -> Option<&'a Modelo> {
    catalogo.modelos.iter().find(|m| {
        m.apartado == Apartado::Voz
            && m.motor == MOTOR
            && !m.oculto
            && m.idiomas.iter().any(|i| i == idioma)
    })
}

/// Si el modelo trae esa voz, el archivo que la guarda.
pub(crate) fn archivo_de_voz<'a>(
    modelo: &'a Modelo,
    voz: &VozPocket,
) -> Option<&'a crate::catalogo::Archivo> {
    modelo.archivos.iter().find(|a| {
        a.rol == "voz" && Path::new(&a.destino).file_stem().is_some_and(|n| n == voz.archivo)
    })
}

fn revisar_procesador() -> Resultado<()> {
    #[cfg(target_arch = "x86_64")]
    if !std::arch::is_x86_feature_detected!("avx2") {
        return Err(Error::nuevo(
            "Estas voces necesitan un procesador con AVX2 (casi todos desde 2014), y el de este equipo no lo tiene.",
        ));
    }
    Ok(())
}

/// Todo lo necesario para narrar con una voz, ya comprobado.
pub(crate) struct Lista {
    pub modelo_id: String,
    programa: PathBuf,
    configuracion: String,
    voz: PathBuf,
}

/// Una ruta entre comillas para YAML (un texto JSON también lo es).
fn citar(ruta: &Path) -> Resultado<String> {
    Ok(serde_json::to_string(&ruta.to_string_lossy())?)
}

fn configuracion(plantilla: &str, modelo: &Path, tokenizador: &Path) -> Resultado<String> {
    // Por partes: una ruta que contenga `{tokenizador}` no se vuelve a sustituir.
    let (modelo, tokenizador) = (citar(modelo)?, citar(tokenizador)?);
    Ok(plantilla
        .split("{modelo}")
        .map(|p| p.replace("{tokenizador}", &tokenizador))
        .collect::<Vec<_>>()
        .join(&modelo))
}

pub(crate) fn preparar(env: &Entorno, id: &str, idioma: &str) -> Resultado<Lista> {
    let voz = buscar(id).ok_or_else(|| Error::nuevo("Esa voz ya no existe."))?;
    let no_habla = || Error::nuevo("Esa voz no habla ese idioma. Elige otro.");
    let plantilla = IDIOMAS
        .iter()
        .find(|i| i.codigo == idioma)
        .ok_or_else(no_habla)?
        .plantilla;
    let modelo = modelo_del_idioma(&env.catalogo, idioma).ok_or_else(no_habla)?;
    let archivo = archivo_de_voz(modelo, voz).ok_or_else(no_habla)?;
    revisar_procesador()?;
    let falta = || {
        Error::nuevo(format!(
            "Falta descargar las voces en {}.",
            super::voz::nombre_idioma(idioma)
        ))
    };
    if !listo_para_usar(&env.rutas, &env.catalogo, modelo, &env.equipo) {
        return Err(falta());
    }
    let programa = instalados(&env.rutas, &env.catalogo, MOTOR, &env.equipo)
        .into_iter()
        .next()
        .ok_or_else(falta)?
        .programa;
    let ruta = |rol: &str| {
        modelo
            .archivos
            .iter()
            .find(|a| a.rol == rol)
            .map(|a| env.rutas.archivo_modelo(a))
            .ok_or_else(|| Error::nuevo("A esas voces les falta un archivo."))
    };
    Ok(Lista {
        modelo_id: modelo.id.clone(),
        programa,
        configuracion: configuracion(plantilla, &ruta("modelo")?, &ruta("tokenizador")?)?,
        voz: env.rutas.archivo_modelo(archivo),
    })
}

/// Los trozos con algo que pronunciar.
fn partes(texto: &str) -> Vec<String> {
    trozos(&texto.replace('\0', " "), LETRAS)
        .into_iter()
        .filter(|t| t.chars().any(char::is_alphanumeric))
        .collect()
}

/// Narra el texto a un WAV. Sin nada que pronunciar, el WAV queda vacío.
/// `avance(hechas, total)`.
pub(crate) async fn narrar(
    env: &Entorno,
    lista: &Lista,
    texto: &str,
    velocidad: f32,
    salida: &Path,
    ctx: &Contexto,
    avance: &mut (dyn FnMut(usize, usize) + Send),
) -> Resultado<()> {
    let temporal = Temporal::nueva(&env.rutas)?;
    let yaml = temporal.ruta().join("voz.yaml");
    std::fs::write(&yaml, &lista.configuracion)?;
    let trozo = temporal.ruta().join("trozo.wav");
    let partes = partes(texto);
    let mut audio: Vec<f32> = Vec::new();
    let mut frecuencia = 24_000;
    for (i, parte) in partes.iter().enumerate() {
        if ctx.cancelado() {
            return Err(Error::Cancelado);
        }
        avance(i, partes.len());
        let _ = std::fs::remove_file(&trozo);
        let mut c = comando(&lista.programa);
        c.current_dir(temporal.ruta())
            .env("HF_HUB_OFFLINE", "1")
            .args(["generate", "--quantize", "--config"])
            .arg(&yaml)
            .arg("--voice")
            .arg(&lista.voz)
            // Con `=`, un texto que empiece por «-» no parece una opción.
            .arg(format!("--text={parte}"))
            .arg("--output-path")
            .arg(&trozo);
        ejecutar(c, "El motor de voz", &env.rutas, ctx, &mut |_| {}).await?;
        let (muestras, f) = leer_wav(&trozo)?;
        if muestras.is_empty() {
            return Err(Error::nuevo("El motor no generó audio."));
        }
        frecuencia = f;
        if !audio.is_empty() {
            audio.resize(audio.len() + f as usize / 4, 0.0);
        }
        audio.extend(muestras);
    }
    let salida = salida.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let audio = cambiar_velocidad(&audio, frecuencia, velocidad);
        escribir_wav(&salida, &audio, frecuencia)
    })
    .await
    .map_err(|_| Error::nuevo("No se pudo preparar el audio."))?
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn voces_configuracion_y_trozos() {
        assert_eq!(buscar("pocket-bill_boerst").unwrap().nombre, "Bill");
        for mala in ["pocket-", "pocket-javert", "lola", "pocket-../lola", "sid-0"] {
            assert!(buscar(mala).is_none(), "{mala}");
        }
        let ruta = Path::new(r"C:\Users\José Ñ\{tokenizador}\model.safetensors");
        let yaml = configuracion(IDIOMAS[0].plantilla, ruta, Path::new("/a b/t.json")).unwrap();
        let citada = r#""C:\\Users\\José Ñ\\{tokenizador}\\model.safetensors""#;
        assert_eq!(yaml.matches(citada).count(), 2, "{yaml}");
        assert!(yaml.contains(r#"tokenizer_path: "/a b/t.json""#), "{yaml}");

        assert!(partes("  ¿? … - \0").is_empty());
        let largo = "Una frase de prueba con su punto. ".repeat(100);
        let p = partes(&largo);
        assert!(p.len() > 4 && p.iter().all(|t| t.chars().count() <= 600 && t.ends_with('.')));
        assert_eq!(p.join(" "), largo.trim());
    }
}
