//! Modelos que añade el usuario, desde Hugging Face o desde un archivo suyo.

use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};

use crate::catalogo::{Apartado, Archivo, Catalogo, Modelo};
use crate::rutas::{escribir_seguro, Rutas};
use crate::{descargas, Error, Resultado};

const ACEPTADAS: [&str; 4] = [".gguf", ".safetensors", ".bin", ".onnx"];
const PELIGROSAS: [&str; 3] = [".ckpt", ".pt", ".pth"];
const GIB: f64 = (1u64 << 30) as f64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivoHf {
    pub ruta: String,
    pub bytes: u64,
    pub compatible: bool,
    pub motivo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoHf {
    pub repo: String,
    pub licencia: String,
    pub archivos: Vec<ArchivoHf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Propuesta {
    pub nombre: String,
    pub apartado: Apartado,
    /// Id del modelo del catálogo que se usa de plantilla.
    pub familia: String,
    #[serde(default)]
    pub archivo_url: Option<String>,
    #[serde(default)]
    pub ruta_local: Option<PathBuf>,
}

/// Un enlace de Hugging Face ya entendido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enlace {
    pub repo: String,
    pub revision: String,
    pub archivo: Option<String>,
}

/// Acepta la dirección de un repositorio o de un archivo, o `usuario/repo`.
pub fn analizar_enlace(enlace: &str) -> Resultado<Enlace> {
    let mal = || {
        Error::nuevo(
            "No parece un enlace de Hugging Face. Pega la dirección de un modelo o escribe usuario/repo.",
        )
    };
    let mut t = enlace.trim();
    let mut es_url = false;
    for prefijo in ["https://", "http://"] {
        if let Some(resto) = t.strip_prefix(prefijo) {
            t = resto;
            es_url = true;
        }
    }
    let t = t.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    let mut partes: Vec<String> = t.split('/').map(sin_porcentajes).collect();
    let dominio = ["huggingface.co", "www.huggingface.co", "hf.co"]
        .contains(&partes[0].to_lowercase().as_str());
    if dominio {
        partes.remove(0);
    } else if es_url || partes.len() != 2 {
        return Err(mal());
    }
    if partes.len() < 2 || partes[0] == "datasets" || partes[0] == "spaces" {
        return Err(mal());
    }
    let valido = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    };
    if !valido(&partes[0]) || !valido(&partes[1]) {
        return Err(mal());
    }
    let repo = format!("{}/{}", partes[0], partes[1]);
    let (mut revision, mut archivo) = ("main".to_string(), None);
    if let Some(tipo) = partes.get(2) {
        revision = partes.get(3).ok_or_else(mal)?.clone();
        match tipo.as_str() {
            "blob" | "resolve" if partes.len() > 4 => archivo = Some(partes[4..].join("/")),
            "tree" => {}
            _ => return Err(mal()),
        }
    }
    Ok(Enlace {
        repo,
        revision,
        archivo,
    })
}

fn sin_porcentajes(s: &str) -> String {
    let b = s.as_bytes();
    let mut salida = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |x: u8| (x as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(a), Some(c)) = (hex(b[i + 1]), hex(b[i + 2])) {
                salida.push((a * 16 + c) as u8);
                i += 3;
                continue;
            }
        }
        salida.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&salida).into_owned()
}

const BIN_AJENO: &str = "Ese .bin no es un modelo de ggml (por dentro es de otro tipo, y algunos pueden ejecutar programas ocultos al abrirlos). Busca la versión .gguf o .safetensors.";

fn es_bin(nombre: &str) -> bool {
    nombre.to_lowercase().ends_with(".bin")
}

/// Los primeros bytes de un archivo de ggml (antiguo o GGUF).
fn es_ggml(cabecera: &[u8]) -> bool {
    matches!(cabecera.get(..4), Some(b"lmgg" | b"GGUF"))
}

/// Si la app sabe usar ese archivo y, si no, por qué.
fn revisar(nombre: &str) -> Result<(), &'static str> {
    let n = nombre.to_lowercase();
    if ACEPTADAS.iter().any(|e| n.ends_with(e)) {
        Ok(())
    } else if PELIGROSAS.iter().any(|e| n.ends_with(e)) {
        Err("Por seguridad no se admite: este formato puede ejecutar programas ocultos al abrirlo. Busca la versión .safetensors o .gguf.")
    } else {
        Err("No es un archivo de modelo que la app sepa usar.")
    }
}

/// Acceso a la web de Hugging Face.
pub struct Hf {
    cliente: reqwest::Client,
    token: String,
    base: String,
}

#[derive(Deserialize)]
struct InfoRepo {
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default, rename = "cardData")]
    ficha: Option<serde_json::Value>,
    #[serde(default)]
    siblings: Vec<Hermano>,
}

#[derive(Deserialize)]
struct Hermano {
    rfilename: String,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    lfs: Option<Lfs>,
}

#[derive(Deserialize)]
struct Lfs {
    #[serde(default)]
    sha256: Option<String>,
    #[serde(default)]
    size: Option<u64>,
}

impl Hermano {
    fn bytes(&self) -> u64 {
        self.size
            .or_else(|| self.lfs.as_ref()?.size)
            .unwrap_or_default()
    }
}

impl InfoRepo {
    fn licencia(&self) -> String {
        self.ficha
            .as_ref()
            .and_then(|f| f.get("license")?.as_str())
            .or_else(|| self.tags.iter().find_map(|t| t.strip_prefix("license:")))
            .unwrap_or("desconocida")
            .to_string()
    }
}

impl Hf {
    pub fn nuevo(token: &str) -> Resultado<Hf> {
        // La política por defecto quita el token al cambiar de sitio.
        let cliente = reqwest::Client::builder()
            .https_only(true)
            .timeout(Duration::from_secs(30))
            .user_agent("WeddellRustudio/2")
            .build()?;
        Ok(Hf {
            cliente,
            token: token.trim().to_string(),
            base: "https://huggingface.co".to_string(),
        })
    }

    /// `base` seguida de los trozos, codificados.
    fn url(&self, trozos: &[&str]) -> Resultado<Url> {
        let mut url = Url::parse(&self.base).map_err(|_| Error::nuevo("Dirección no válida."))?;
        url.path_segments_mut()
            .map_err(|_| Error::nuevo("Dirección no válida."))?
            .pop_if_empty()
            .extend(trozos.iter().flat_map(|t| t.split('/')));
        Ok(url)
    }

    async fn info(&self, enlace: &Enlace) -> Resultado<InfoRepo> {
        let mut url = self.url(&["api/models", &enlace.repo])?;
        if enlace.revision != "main" {
            url.path_segments_mut()
                .map_err(|_| Error::nuevo("Dirección no válida."))?
                .push("revision")
                .push(&enlace.revision);
        }
        url.set_query(Some("blobs=true"));
        let mut pedido = self.cliente.get(url);
        if !self.token.is_empty() {
            pedido = pedido.bearer_auth(&self.token);
        }
        let respuesta = pedido.send().await?;
        match respuesta.status() {
            s if s.is_success() => Ok(serde_json::from_slice(&respuesta.bytes().await?)?),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => {
                Err(Error::nuevo(
                    "No se encontró ese modelo. Si es privado o pide aceptar condiciones, pon tu token en Ajustes.",
                ))
            }
            s => Err(Error::nuevo(format!(
                "Hugging Face respondió con el error {}. Prueba más tarde.",
                s.as_u16()
            ))),
        }
    }

    pub async fn inspeccionar(&self, enlace: &str) -> Resultado<RepoHf> {
        let enlace = analizar_enlace(enlace)?;
        let info = self.info(&enlace).await?;
        let archivos = info
            .siblings
            .iter()
            .filter(|h| enlace.archivo.as_ref().is_none_or(|a| *a == h.rfilename))
            .map(|h| {
                let revision = revisar(&h.rfilename);
                ArchivoHf {
                    ruta: h.rfilename.clone(),
                    bytes: h.bytes(),
                    compatible: revision.is_ok(),
                    motivo: revision.err().unwrap_or("Se puede usar.").to_string(),
                }
            })
            .collect();
        Ok(RepoHf {
            licencia: info.licencia(),
            repo: enlace.repo,
            archivos,
        })
    }

    /// Pide solo los 4 primeros bytes de un `.bin` para saber qué es.
    async fn comprobar_bin(&self, url: &Url) -> Resultado<()> {
        let mut pedido = self
            .cliente
            .get(url.clone())
            .header(reqwest::header::RANGE, "bytes=0-3");
        if !self.token.is_empty() {
            pedido = pedido.bearer_auth(&self.token);
        }
        let mut respuesta = pedido.send().await?.error_for_status()?;
        // Si el servidor ignora el Range, se corta en cuanto llegan 4 bytes.
        let mut cabecera = Vec::new();
        while cabecera.len() < 4 {
            let Some(trozo) = respuesta.chunk().await? else {
                break;
            };
            cabecera.extend_from_slice(&trozo);
        }
        if es_ggml(&cabecera) {
            Ok(())
        } else {
            Err(Error::nuevo(BIN_AJENO))
        }
    }

    /// El archivo principal y la licencia de un enlace a un archivo.
    async fn archivo(&self, direccion: &str, id: &str) -> Resultado<(Archivo, String)> {
        let enlace = analizar_enlace(direccion)?;
        let Some(ruta) = enlace.archivo.clone() else {
            return Err(Error::nuevo("Elige un archivo concreto del repositorio."));
        };
        revisar(&ruta).map_err(Error::nuevo)?;
        let info = self.info(&enlace).await?;
        let hermano = info
            .siblings
            .iter()
            .find(|h| h.rfilename == ruta)
            .ok_or_else(|| Error::nuevo("Ese archivo no está en el repositorio."))?;
        let nombre = ruta
            .rsplit(['/', '\\', ':'])
            .next()
            .unwrap_or(&ruta)
            .to_string();
        let mut url = self.url(&[&enlace.repo, "resolve"])?;
        url.path_segments_mut()
            .map_err(|_| Error::nuevo("Dirección no válida."))?
            .push(&enlace.revision)
            .extend(ruta.split('/'));
        if es_bin(&ruta) {
            self.comprobar_bin(&url).await?;
        }
        let archivo = Archivo {
            url: url.to_string(),
            destino: format!("propios/{id}/{nombre}"),
            bytes: hermano.bytes(),
            sha256: hermano.lfs.as_ref().and_then(|l| l.sha256.clone()),
            rol: String::new(),
        };
        Ok((archivo, info.licencia()))
    }
}

pub async fn inspeccionar_hf(enlace: &str, token: &str) -> Resultado<RepoHf> {
    Hf::nuevo(token)?.inspeccionar(enlace).await
}

/// Los modelos propios guardados. Si el archivo está dañado, ninguno.
pub fn cargar(rutas: &Rutas) -> Vec<Modelo> {
    leer(rutas).unwrap_or_default()
}

fn leer(rutas: &Rutas) -> Resultado<Vec<Modelo>> {
    match std::fs::read(rutas.propias()) {
        Ok(b) => Ok(serde_json::from_slice(&b)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.into()),
    }
}

fn guardar(rutas: &Rutas, modelos: &[Modelo]) -> Resultado<()> {
    escribir_seguro(&rutas.propias(), &serde_json::to_vec_pretty(modelos)?)
}

fn archivo_local(ruta: &Path) -> Resultado<Archivo> {
    use std::io::Read;
    revisar(&ruta.to_string_lossy()).map_err(Error::nuevo)?;
    let ruta = std::path::absolute(ruta)?;
    let datos = std::fs::metadata(&ruta)
        .ok()
        .filter(|m| m.is_file())
        .ok_or_else(|| Error::nuevo("No se encuentra ese archivo."))?;
    if es_bin(&ruta.to_string_lossy()) {
        let mut cabecera = Vec::new();
        std::io::Read::take(std::fs::File::open(&ruta)?, 4).read_to_end(&mut cabecera)?;
        if !es_ggml(&cabecera) {
            return Err(Error::nuevo(BIN_AJENO));
        }
    }
    let destino = ruta
        .to_str()
        .ok_or_else(|| Error::nuevo("La ruta del archivo tiene caracteres que no se pueden usar."))?;
    Ok(Archivo {
        url: String::new(),
        destino: destino.to_string(),
        bytes: datos.len(),
        sha256: None,
        rol: String::new(),
    })
}

fn id_libre(nombre: &str, ocupado: impl Fn(&str) -> bool) -> String {
    let limpio: String = nombre
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let limpio = limpio
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let limpio: String = limpio.chars().take(40).collect();
    let base = format!("propio-{}", if limpio.is_empty() { "ia" } else { &limpio });
    std::iter::once(base.clone())
        .chain((2..).map(|n| format!("{base}-{n}")))
        .find(|id| !ocupado(id))
        .unwrap_or(base)
}

/// Copia la plantilla cambiando solo el archivo principal, y estima lo que pide
/// según cuánto más (o menos) pesa.
fn desde_plantilla(plantilla: &Modelo, mut principal: Archivo) -> Resultado<Modelo> {
    let posicion = ["difusion", "modelo"]
        .iter()
        .find_map(|rol| plantilla.archivos.iter().position(|a| a.rol == *rol))
        .ok_or_else(|| Error::nuevo("Esa familia no permite cambiar el archivo principal."))?;
    let mut m = plantilla.clone();
    principal.rol = m.archivos[posicion].rol.clone();
    let extra = ((principal.bytes as f64 - m.archivos[posicion].bytes as f64) / GIB) as f32;
    let ajustar = |valor: f32, minimo: f32| (valor + extra).ceil().max(minimo);
    m.vram_min_gb = ajustar(m.vram_min_gb, 2.0);
    m.vram_ideal_gb = ajustar(m.vram_ideal_gb, 3.0);
    m.ram_min_gb = ajustar(m.ram_min_gb, 8.0);
    m.archivos[posicion] = principal;
    m.propia = true;
    m.comercial = false;
    Ok(m)
}

/// Añade un modelo, lo guarda en `propias.json` y lo devuelve.
/// Si es de Hugging Face queda pendiente de descargar.
pub async fn anadir(
    rutas: &Rutas,
    catalogo: &Catalogo,
    hf: &Hf,
    propuesta: Propuesta,
) -> Resultado<Modelo> {
    let nombre = propuesta.nombre.trim().to_string();
    if nombre.is_empty() {
        return Err(Error::nuevo("Ponle un nombre a tu IA."));
    }
    let plantilla = catalogo
        .modelo(&propuesta.familia)
        .filter(|m| !m.propia)
        .ok_or_else(|| Error::nuevo("Elige una familia de la lista."))?;
    if plantilla.apartado != propuesta.apartado {
        return Err(Error::nuevo("Esa familia es de otro apartado."));
    }
    let ocupado = |id: &str| {
        catalogo.modelo(id).is_some()
            || cargar(rutas).iter().any(|m| m.id == id)
            || rutas.modelos().join("propios").join(id).exists()
    };
    let id = id_libre(&nombre, ocupado);
    let (principal, licencia) = match (&propuesta.archivo_url, &propuesta.ruta_local) {
        (Some(url), None) => hf.archivo(url, &id).await?,
        (None, Some(ruta)) => (archivo_local(ruta)?, "desconocida".to_string()),
        _ => {
            return Err(Error::nuevo(
                "Indica un enlace de Hugging Face o un archivo de tu equipo (solo uno).",
            ))
        }
    };
    let mut modelo = desde_plantilla(plantilla, principal)?;
    modelo.id = id;
    modelo.nombre = nombre;
    modelo.licencia = licencia;
    modelo.resumen = format!(
        "Añadida por ti, a partir de {}. Lo que pide es estimado.",
        plantilla.nombre
    );
    // Se vuelve a leer justo antes de guardar; si está dañado, no se pisa.
    let mut todos = leer(rutas)?;
    todos.push(modelo.clone());
    guardar(rutas, &todos)?;
    Ok(modelo)
}

/// Quita un modelo propio y borra lo que se descargó para él. Los archivos
/// locales del usuario se quedan donde están.
pub fn quitar(rutas: &Rutas, catalogo: &Catalogo, id: &str) -> Resultado<()> {
    let mut todos = leer(rutas)?;
    let Some(posicion) = todos.iter().position(|m| m.id == id) else {
        return Err(Error::nuevo("Esa IA no es una de las que añadiste."));
    };
    let completo = catalogo.clone().con_propios(todos.clone());
    descargas::borrar_modelo(rutas, &completo, id, &[])?;
    todos.remove(posicion);
    guardar(rutas, &todos)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::{servidor, Respuesta};

    #[test]
    fn un_bin_solo_si_es_de_ggml() {
        let d = crate::pruebas::carpeta("bin");
        std::fs::write(d.join("bueno.bin"), b"lmggresto").unwrap();
        std::fs::write(d.join("malo.bin"), b"PK\x03\x04pickle").unwrap();
        std::fs::write(d.join("corto.bin"), b"lm").unwrap();
        assert!(archivo_local(&d.join("bueno.bin")).is_ok());
        for mal in ["malo.bin", "corto.bin"] {
            let e = archivo_local(&d.join(mal)).unwrap_err().to_string();
            assert!(e.contains("ggml"), "{e}");
        }
    }

    #[tokio::test]
    async fn un_bin_remoto_se_mira_con_cuatro_bytes() {
        let s = servidor(|p: &crate::pruebas::Pedido| {
            let cuerpo: &[u8] = if p.ruta.contains("bueno") { b"lmgg" } else { b"PK\x03\x04" };
            Respuesta::nueva(206, cuerpo.to_vec())
        })
        .await;
        let hf = Hf {
            cliente: reqwest::Client::new(),
            token: String::new(),
            base: s.base.clone(),
        };
        let url = |n: &str| Url::parse(&format!("{}/{n}.bin", s.base)).unwrap();
        hf.comprobar_bin(&url("bueno")).await.unwrap();
        assert!(hf.comprobar_bin(&url("malo")).await.is_err());
        assert!(s.pedidos().iter().all(|p| p.cabecera("range") == Some("bytes=0-3")));
    }

    #[test]
    fn enlaces() {
        let e = |t| analizar_enlace(t).unwrap();
        assert_eq!(e("leejet/Z-Image-Turbo-GGUF").repo, "leejet/Z-Image-Turbo-GGUF");
        assert_eq!(e(" https://huggingface.co/a/b/ ").archivo, None);
        let x = e("https://huggingface.co/a/b/blob/main/sub/m%20x.gguf?download=true");
        assert_eq!(x.archivo.as_deref(), Some("sub/m x.gguf"));
        assert_eq!(e("huggingface.co/a/b/resolve/v2/m.gguf").revision, "v2");
        for mal in [
            "",
            "solo",
            "https://ejemplo.com/a/b",
            "https://huggingface.co/datasets/a/b",
            "a/b/c",
            "../x",
        ] {
            assert!(analizar_enlace(mal).is_err(), "{mal}");
        }
    }

    fn hf_de_prueba(base: String) -> Hf {
        Hf {
            cliente: reqwest::Client::builder().no_proxy().build().unwrap(),
            token: String::new(),
            base,
        }
    }

    const REPO: &str = r#"{"cardData":{"license":"apache-2.0"},"siblings":[
        {"rfilename":"modelo.gguf","size":3000000000,"lfs":{"sha256":"abc","size":3000000000}},
        {"rfilename":"viejo.ckpt","size":10},{"rfilename":"README.md","size":1}]}"#;

    #[tokio::test]
    async fn inspecciona_anade_y_quita() {
        let web = servidor(|_| Respuesta::bien(REPO.as_bytes().to_vec())).await;
        let hf = hf_de_prueba(web.base.clone());
        let repo = hf.inspeccionar("usuario/repo").await.unwrap();
        assert_eq!(repo.licencia, "apache-2.0");
        let compatibles: Vec<_> = repo.archivos.iter().map(|a| a.compatible).collect();
        assert_eq!(compatibles, [true, false, false]);
        assert!(repo.archivos[1].motivo.contains("seguridad"));
        assert!(web.pedidos()[0].ruta.contains("/api/models/usuario/repo?blobs=true"));

        let d = crate::pruebas::carpeta("propias de José Núñez");
        let r = Rutas::nuevas(d.join("mis datos"));
        let c = Catalogo::incluido().unwrap();
        let mut p = Propuesta {
            nombre: "Mi Modelo ñ".into(),
            apartado: Apartado::Imagen,
            familia: "flux2-klein-q4".into(),
            archivo_url: Some("https://huggingface.co/usuario/repo/blob/main/modelo.gguf".into()),
            ruta_local: None,
        };
        let m = anadir(&r, &c, &hf, p.clone()).await.unwrap();
        assert!(m.propia && !m.comercial);
        assert_eq!(m.archivos.len(), 3);
        assert_eq!(m.archivos[0].destino, format!("propios/{}/modelo.gguf", m.id));
        assert_eq!(m.archivos[0].sha256.as_deref(), Some("abc"));
        // 3.0e9 bytes pesan unos 0.5 GiB más que la plantilla.
        assert_eq!((m.vram_min_gb, m.vram_ideal_gb, m.ram_min_gb), (5.0, 8.0, 13.0));

        let local = d.join("mi copia.safetensors");
        std::fs::write(&local, b"datos").unwrap();
        p.archivo_url = None;
        p.ruta_local = Some(local.clone());
        let l = anadir(&r, &c, &hf, p.clone()).await.unwrap();
        assert_ne!(l.id, m.id);
        assert_eq!(r.archivo_modelo(&l.archivos[0]), local);
        assert_eq!(cargar(&r).len(), 2);

        p.ruta_local = Some(d.join("malo.pth"));
        let error = anadir(&r, &c, &hf, p).await.unwrap_err().to_string();
        assert!(error.contains("seguridad"), "{error}");

        quitar(&r, &c, &l.id).unwrap();
        assert!(local.exists(), "lo del usuario no se borra");
        assert!(quitar(&r, &c, "flux2-klein-q4").is_err());
        assert_eq!(cargar(&r).len(), 1);
    }
}
