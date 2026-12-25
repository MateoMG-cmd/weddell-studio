//! Avisa si en GitHub hay una versión más nueva de la app y, en Windows, baja y
//! abre su instalador. No envía ningún dato de la persona.

use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::catalogo::Archivo;
use crate::descargas::{sha256_de, Descargador};
use crate::rutas::Rutas;
use crate::trabajos::Contexto;
use crate::{Error, Resultado};

/// Al compilar con esta variable, la app busca en un servidor de pruebas.
const PRUEBA: Option<&str> = option_env!("WEDDELL_API_PRUEBA");
const API: &str = match PRUEBA {
    Some(direccion) => direccion,
    None => "https://api.github.com/repos/MateoMG-cmd/weddell-rustudio/releases/latest",
};
const PAGINA: &str = "https://github.com/MateoMG-cmd/weddell-rustudio/releases/tag/";
const DESCARGAS: &str = "https://github.com/MateoMG-cmd/weddell-rustudio/releases/download/";
const FINAL: &str = "_x64-setup.exe";

/// Dónde se baja el instalador. Se vacía al abrir la app.
pub fn carpeta(rutas: &Rutas) -> PathBuf {
    rutas.base().join("actualizacion")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Novedad {
    pub version: String,
    /// Página de la versión, con los instaladores.
    pub enlace: String,
    /// Bytes del instalador; `None` si aquí se descarga a mano.
    pub bytes: Option<u64>,
    #[serde(skip)]
    instalador: Option<Instalador>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Instalador {
    url: String,
    bytes: u64,
    sha256: String,
}

#[derive(Deserialize)]
struct Adjunto {
    name: String,
    size: u64,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

/// El instalador de Windows, solo si viene de este repositorio y con su huella.
fn instalador(adjuntos: Vec<Adjunto>, descargas: &str) -> Option<Instalador> {
    let a = adjuntos.into_iter().find(|a| a.name.ends_with(FINAL))?;
    let sha256 = a.digest?.strip_prefix("sha256:")?.to_ascii_lowercase();
    let huella = sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
    (huella && a.size > 0 && a.browser_download_url.starts_with(descargas)).then_some(Instalador {
        url: a.browser_download_url,
        bytes: a.size,
        sha256,
    })
}

/// Un instalador ya bajado, listo para abrirse.
#[derive(Debug, Clone)]
pub struct Bajado {
    pub ruta: PathBuf,
    sha256: String,
}

impl Novedad {
    /// Baja el instalador y comprueba su huella.
    pub async fn bajar(&self, rutas: &Rutas, ctx: &Contexto) -> Resultado<Bajado> {
        let mut d = Descargador::nuevo("")?;
        if PRUEBA.is_some() {
            d.permitir_http();
        }
        self.bajar_con(&d, rutas, ctx).await
    }

    async fn bajar_con(&self, d: &Descargador, rutas: &Rutas, ctx: &Contexto) -> Resultado<Bajado> {
        let i = self
            .instalador
            .as_ref()
            .ok_or_else(|| Error::nuevo("Esta versión se descarga desde su página."))?;
        let ruta = carpeta(rutas).join(format!("Weddell-Rustudio-{}{FINAL}", self.version));
        let archivo = Archivo {
            url: i.url.clone(),
            destino: String::new(),
            bytes: i.bytes,
            sha256: Some(i.sha256.clone()),
            rol: "instalador".into(),
        };
        d.archivo(&archivo, &ruta, ctx, &|b| {
            let parte = (b as f64 / i.bytes as f64) as f32;
            ctx.progreso(Some(parte), "Descargando la versión nueva…");
        })
        .await?;
        let bajado = Bajado {
            ruta,
            sha256: i.sha256.clone(),
        };
        bajado.comprobar()?;
        Ok(bajado)
    }
}

impl Bajado {
    /// Que siga siendo el archivo publicado; si no, lo borra.
    fn comprobar(&self) -> Resultado<()> {
        if sha256_de(&self.ruta)? == self.sha256 {
            return Ok(());
        }
        let _ = std::fs::remove_file(&self.ruta);
        Err(Error::nuevo(
            "El instalador descargado no es el original y se borró. Vuelve a intentarlo.",
        ))
    }

    /// Abre el instalador: muestra su avance, conserva los datos y vuelve a
    /// abrir la app al terminar. La app debe cerrarse justo después.
    pub fn abrir(&self) -> Resultado<()> {
        self.comprobar()?;
        std::process::Command::new(&self.ruta)
            .args(["/P", "/R", "/UPDATE"])
            .current_dir(self.ruta.parent().unwrap_or(Path::new(".")))
            .spawn()
            .map(drop)
            .map_err(|_| {
                Error::nuevo(
                    "Windows no dejó abrir el instalador. Descárgalo desde la página de la versión.",
                )
            })
    }
}

/// Solo `2.1.0` o `v2.1.0`; las de prueba (`2.1.0-beta`) no cuentan.
fn numeros(version: &str) -> Option<[u32; 3]> {
    let mut partes = version.strip_prefix('v').unwrap_or(version).split('.');
    let mut n = [0; 3];
    for x in &mut n {
        let p = partes.next()?;
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *x = p.parse().ok()?;
    }
    partes.next().is_none().then_some(n)
}

/// La versión publicada, si es más nueva que `actual`.
pub async fn buscar(actual: &str) -> Resultado<Option<Novedad>> {
    let cliente = reqwest::Client::builder()
        .https_only(PRUEBA.is_none())
        .user_agent("WeddellRustudio/2")
        .timeout(Duration::from_secs(20))
        .build()?;
    let descargas = if PRUEBA.is_some() { "http://127.0.0.1" } else { DESCARGAS };
    buscar_en(&cliente, API, descargas, actual).await
}

async fn buscar_en(
    cliente: &reqwest::Client,
    direccion: &str,
    descargas: &str,
    actual: &str,
) -> Resultado<Option<Novedad>> {
    #[derive(Deserialize)]
    struct Publicada {
        tag_name: String,
        #[serde(default)]
        assets: Vec<Adjunto>,
    }
    let r = cliente.get(direccion).send().await?;
    match r.status() {
        // Todavía no hay ninguna publicada.
        StatusCode::NOT_FOUND => return Ok(None),
        s if !s.is_success() => {
            return Err(Error::nuevo(
                "No se pudo comprobar si hay una versión nueva. Inténtalo más tarde.",
            ))
        }
        _ => {}
    }
    let p: Publicada = serde_json::from_slice(&r.bytes().await?)?;
    let etiqueta = p.tag_name;
    let (Some(nueva), Some(mia)) = (numeros(&etiqueta), numeros(actual)) else {
        return Ok(None);
    };
    if nueva <= mia {
        return Ok(None);
    }
    // En Mac y Linux se descarga desde la página.
    let instalador = instalador(p.assets, descargas).filter(|_| cfg!(windows));
    Ok(Some(Novedad {
        version: nueva.map(|n| n.to_string()).join("."),
        enlace: format!("{PAGINA}{etiqueta}"),
        bytes: instalador.as_ref().map(|i| i.bytes),
        instalador,
    }))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::{servidor, Respuesta};

    #[test]
    fn compara_por_numeros_y_descarta_lo_raro() {
        assert!(numeros("v2.10.0") > numeros("2.9.9"));
        for mala in ["", "v2.1", "2.1.0.1", "2.1.0-beta", "2.+1.0", "2.1.0/../x", "2..0"] {
            assert_eq!(numeros(mala), None, "{mala}");
        }
    }

    #[tokio::test]
    async fn avisa_solo_si_la_publicada_es_mas_nueva() {
        let s = servidor(|p| match p.ruta.as_str() {
            "/nada" => Respuesta::nueva(404, Vec::new()),
            "/limite" => Respuesta::nueva(403, Vec::new()),
            _ => Respuesta::bien(br#"{"tag_name":"v2.1.0","otra":1}"#.to_vec()),
        })
        .await;
        let c = reqwest::Client::builder().no_proxy().build().unwrap();
        let ver = |ruta: &str| format!("{}{ruta}", s.base);
        let hay = buscar_en(&c, &ver("/x"), DESCARGAS, "2.0.0").await.unwrap().unwrap();
        assert_eq!(hay.version, "2.1.0");
        assert!(hay.enlace.ends_with("/weddell-rustudio/releases/tag/v2.1.0"));
        assert_eq!(buscar_en(&c, &ver("/x"), DESCARGAS, "2.1.0").await.unwrap(), None);
        assert_eq!(buscar_en(&c, &ver("/x"), DESCARGAS, "3.0.0").await.unwrap(), None);
        assert_eq!(buscar_en(&c, &ver("/nada"), DESCARGAS, "2.0.0").await.unwrap(), None);
        assert!(buscar_en(&c, &ver("/limite"), DESCARGAS, "2.0.0").await.is_err());
    }

    #[test]
    fn solo_acepta_el_instalador_de_este_repositorio() {
        let hash = "AB".repeat(32);
        let a = |nombre: &str, url: &str, digest: Option<String>| {
            instalador(
                vec![Adjunto {
                    name: nombre.into(),
                    size: 5,
                    browser_download_url: url.into(),
                    digest,
                }],
                DESCARGAS,
            )
        };
        let bueno = "Weddell.Rustudio_2.1.0_x64-setup.exe";
        let url = format!("{DESCARGAS}v2.1.0/{bueno}");
        let huella = Some(format!("sha256:{hash}"));
        assert_eq!(a(bueno, &url, huella.clone()).unwrap().sha256, hash.to_lowercase());
        assert!(a("Weddell.dmg", &url, huella.clone()).is_none());
        assert!(a(bueno, "https://github.com/otro/repo/x.exe", huella).is_none());
        assert!(a(bueno, &url, None).is_none());
        assert!(a(bueno, &url, Some("sha256:123".into())).is_none());
    }

    #[tokio::test]
    async fn baja_y_comprueba_el_instalador() {
        let s = servidor(|_| Respuesta::bien(b"instalador".to_vec())).await;
        let rutas = Rutas::nuevas(crate::pruebas::carpeta("actualizar a Begoña"));
        let mut d = Descargador::nuevo("").unwrap();
        d.permitir_http();
        let con = |sha256: &str| Novedad {
            version: "2.1.0".into(),
            enlace: String::new(),
            bytes: Some(10),
            instalador: Some(Instalador {
                url: format!("{}/x", s.base),
                bytes: 10,
                sha256: sha256.into(),
            }),
        };
        let mala = con(&"0".repeat(64));
        assert!(mala.bajar_con(&d, &rutas, &Contexto::suelto()).await.is_err());
        let sha = "3cd492e850ae757a18f455783b25fe60f15354d84c1002fe987a15b18531c5c6";
        let b = con(sha).bajar_con(&d, &rutas, &Contexto::suelto()).await.unwrap();
        assert_eq!(std::fs::read(&b.ruta).unwrap(), b"instalador");
        // Si alguien lo cambia después, no se abre.
        std::fs::write(&b.ruta, b"otra cosa!").unwrap();
        assert!(b.abrir().is_err());
        assert!(!b.ruta.exists());
    }

    /// Pregunta a GitHub de verdad: `cargo test -- --ignored github`.
    #[tokio::test]
    #[ignore]
    async fn github_responde() {
        assert_eq!(buscar("999.0.0").await.unwrap(), None);
        assert!(buscar("0.0.1").await.unwrap().is_some());
    }
}
