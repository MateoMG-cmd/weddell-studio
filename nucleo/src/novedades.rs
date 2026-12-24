//! Avisa si en GitHub hay una versión más nueva de la app. Solo pregunta: no
//! descarga ni instala nada, y no envía ningún dato de la persona.

use std::time::Duration;

use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::{Error, Resultado};

const API: &str = "https://api.github.com/repos/MateoMG-cmd/weddell-rustudio/releases/latest";
const PAGINA: &str = "https://github.com/MateoMG-cmd/weddell-rustudio/releases/tag/";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Novedad {
    pub version: String,
    /// Página de la versión, con los instaladores.
    pub enlace: String,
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
        .https_only(true)
        .user_agent("WeddellRustudio/2")
        .timeout(Duration::from_secs(20))
        .build()?;
    buscar_en(&cliente, API, actual).await
}

async fn buscar_en(
    cliente: &reqwest::Client,
    direccion: &str,
    actual: &str,
) -> Resultado<Option<Novedad>> {
    #[derive(Deserialize)]
    struct Publicada {
        tag_name: String,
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
    let etiqueta = serde_json::from_slice::<Publicada>(&r.bytes().await?)?.tag_name;
    let (Some(nueva), Some(mia)) = (numeros(&etiqueta), numeros(actual)) else {
        return Ok(None);
    };
    Ok((nueva > mia).then(|| Novedad {
        version: nueva.map(|n| n.to_string()).join("."),
        enlace: format!("{PAGINA}{etiqueta}"),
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
        let hay = buscar_en(&c, &ver("/x"), "2.0.0").await.unwrap().unwrap();
        assert_eq!(hay.version, "2.1.0");
        assert!(hay.enlace.ends_with("/weddell-rustudio/releases/tag/v2.1.0"));
        assert_eq!(buscar_en(&c, &ver("/x"), "2.1.0").await.unwrap(), None);
        assert_eq!(buscar_en(&c, &ver("/x"), "3.0.0").await.unwrap(), None);
        assert_eq!(buscar_en(&c, &ver("/nada"), "2.0.0").await.unwrap(), None);
        assert!(buscar_en(&c, &ver("/limite"), "2.0.0").await.is_err());
    }

    /// Pregunta a GitHub de verdad: `cargo test -- --ignored github`.
    #[tokio::test]
    #[ignore]
    async fn github_responde() {
        assert_eq!(buscar("999.0.0").await.unwrap(), None);
        assert!(buscar("0.0.1").await.unwrap().is_some());
    }
}
