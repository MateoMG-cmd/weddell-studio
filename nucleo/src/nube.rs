//! Crear en la nube con espacios públicos de Hugging Face (API de Gradio).
//! Solo se usa si la persona lo elige en esa pantalla.

use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder, Url};
use serde_json::{json, Value};

use crate::medios::nombre_libre;
use crate::trabajos::Contexto;
use crate::{Error, Resultado};

const IMAGEN: &str = "https://black-forest-labs-flux-1-schnell.hf.space";
const VIDEO: &str = "https://zerogpu-aoti-wan2-2-fp8da-aoti-faster.hf.space";
/// Lo que no queremos ver en el video.
const NEGATIVO: &str = "static, blurry, low quality, worst quality, deformed, watermark, text";

#[derive(Clone)]
pub struct Nube {
    pub(crate) imagen: String,
    pub(crate) video: String,
    token: String,
}

impl Nube {
    pub fn nueva(token_hf: &str) -> Nube {
        Nube {
            imagen: IMAGEN.into(),
            video: VIDEO.into(),
            token: token_hf.trim().to_string(),
        }
    }

    pub async fn imagen(
        &self,
        texto: &str,
        semilla: i64,
        ancho: u32,
        alto: u32,
        salida: &Path,
        ctx: &Contexto,
    ) -> Resultado<PathBuf> {
        let ajustar = |v: u32| v.clamp(256, 2048) / 32 * 32;
        let datos = json!([texto, semilla, false, ajustar(ancho), ajustar(alto), 4]);
        let sesion = Sesion::nueva(&self.imagen, &self.token)?;
        let url = sesion.llamar("infer", datos, ctx).await?;
        sesion.bajar(&url, salida, "imagen", "webp", ctx).await
    }

    pub async fn video(
        &self,
        imagen: &Path,
        texto: &str,
        segundos: f32,
        salida: &Path,
        ctx: &Contexto,
    ) -> Resultado<PathBuf> {
        let sesion = Sesion::nueva(&self.video, &self.token)?;
        ctx.progreso(None, "Subiendo tu imagen…");
        let subida = sesion.subir(imagen, ctx).await?;
        let texto = if texto.is_empty() {
            "make this image come alive, cinematic motion, smooth animation"
        } else {
            texto
        };
        let datos = json!([
            {"path": subida, "meta": {"_type": "gradio.FileData"}},
            texto, 6, NEGATIVO, segundos, 1, 1, 42, true
        ]);
        let url = sesion.llamar("generate_video", datos, ctx).await?;
        sesion.bajar(&url, salida, "video", "mp4", ctx).await
    }
}

struct Sesion<'a> {
    cliente: Client,
    base: Url,
    token: &'a str,
}

fn mensaje_de_error(detalle: &str) -> Error {
    let d = detalle.to_lowercase();
    if d.contains("quota") || d == "null" || d == "429" {
        Error::nuevo(
            "La nube no aceptó el pedido: probablemente se acabó la cuota gratuita de hoy. Inténtalo más tarde, añade tu clave de Hugging Face en Ajustes o usa una IA en tu equipo.",
        )
    } else {
        let corto: String = detalle.chars().take(200).collect();
        Error::nuevo(format!("La nube devolvió un error: {corto}"))
    }
}

/// La primera dirección de archivo que aparezca en la respuesta.
fn primera_url(v: &Value) -> Option<String> {
    match v {
        Value::Object(o) => o
            .get("url")
            .and_then(Value::as_str)
            .map(String::from)
            .or_else(|| o.values().find_map(primera_url)),
        Value::Array(a) => a.iter().find_map(primera_url),
        _ => None,
    }
}

impl<'a> Sesion<'a> {
    fn nueva(base: &str, token: &'a str) -> Resultado<Sesion<'a>> {
        // Sin redirecciones: nada sale a otro servidor.
        let cliente = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(30))
            .read_timeout(Duration::from_secs(600))
            .build()?;
        let base = Url::parse(base).map_err(|_| Error::nuevo("Dirección de la nube no válida."))?;
        Ok(Sesion {
            cliente,
            base,
            token,
        })
    }

    fn url(&self, ruta: &str) -> String {
        format!("{}/{ruta}", self.base.as_str().trim_end_matches('/'))
    }

    async fn enviar(
        &self,
        mut r: RequestBuilder,
        ctx: &Contexto,
    ) -> Resultado<reqwest::Response> {
        if !self.token.is_empty() {
            r = r.bearer_auth(self.token);
        }
        let r = tokio::select! {
            _ = ctx.al_cancelar() => return Err(Error::Cancelado),
            r = r.send() => r
                .map_err(|_| Error::nuevo("No se pudo conectar con la nube. Revisa tu conexión."))?,
        };
        if !r.status().is_success() {
            return Err(mensaje_de_error(&r.status().as_u16().to_string()));
        }
        Ok(r)
    }

    async fn subir(&self, ruta: &Path, ctx: &Contexto) -> Resultado<String> {
        let bytes = std::fs::read(ruta)?;
        if bytes.len() > 20 << 20 {
            return Err(Error::nuevo("La imagen pesa más de 20 MB."));
        }
        let extension = ruta.extension().and_then(|e| e.to_str()).unwrap_or("png");
        let parte = reqwest::multipart::Part::bytes(bytes).file_name(format!("imagen.{extension}"));
        let formulario = reqwest::multipart::Form::new().part("files", parte);
        let r = self
            .enviar(
                self.cliente
                    .post(self.url("gradio_api/upload"))
                    .multipart(formulario),
                ctx,
            )
            .await?;
        let v: Value = serde_json::from_slice(&r.bytes().await?)?;
        v[0].as_str()
            .map(String::from)
            .ok_or_else(|| Error::nuevo("La nube no recibió la imagen."))
    }

    /// Hace el pedido y espera por el flujo de eventos. Devuelve la dirección
    /// del archivo creado.
    async fn llamar(&self, punto: &str, datos: Value, ctx: &Contexto) -> Resultado<String> {
        ctx.progreso(None, "Enviando a la nube…");
        let r = self
            .enviar(
                self.cliente
                    .post(self.url(&format!("gradio_api/call/{punto}")))
                    .header("Content-Type", "application/json")
                    .body(json!({ "data": datos }).to_string()),
                ctx,
            )
            .await?;
        let v: Value = serde_json::from_slice(&r.bytes().await?)?;
        let id = v["event_id"]
            .as_str()
            .filter(|i| i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
            .ok_or_else(|| Error::nuevo("La nube no aceptó el pedido."))?;
        let r = self
            .enviar(
                self.cliente
                    .get(self.url(&format!("gradio_api/call/{punto}/{id}"))),
                ctx,
            )
            .await?;
        ctx.progreso(None, "Esperando turno en la nube…");
        let mut flujo = r.bytes_stream();
        let mut pendiente: Vec<u8> = Vec::new();
        let mut evento = String::new();
        loop {
            let trozo = tokio::select! {
                _ = ctx.al_cancelar() => return Err(Error::Cancelado),
                t = flujo.next() => t,
            };
            let Some(trozo) = trozo else {
                return Err(Error::nuevo("La nube cortó la conexión antes de terminar."));
            };
            pendiente.extend_from_slice(&trozo?);
            if pendiente.len() > 4 << 20 {
                return Err(Error::nuevo("La respuesta de la nube no es válida."));
            }
            while let Some(fin) = pendiente.iter().position(|b| *b == b'\n') {
                let linea: Vec<u8> = pendiente.drain(..=fin).collect();
                let linea = String::from_utf8_lossy(&linea);
                let linea = linea.trim_end();
                if let Some(e) = linea.strip_prefix("event: ") {
                    evento = e.to_string();
                } else if let Some(d) = linea.strip_prefix("data: ") {
                    match evento.as_str() {
                        "error" => return Err(mensaje_de_error(d)),
                        "complete" => {
                            let v: Value = serde_json::from_str(d)?;
                            return primera_url(&v[0])
                                .or_else(|| {
                                    v[0].as_str()
                                        .map(|r| self.url(&format!("gradio_api/file={r}")))
                                })
                                .ok_or_else(|| Error::nuevo("La nube no devolvió ningún archivo."));
                        }
                        "generating" => ctx.progreso(None, "Creando en la nube…"),
                        _ => {}
                    }
                }
            }
        }
    }

    /// Baja el resultado, solo desde el mismo servidor.
    async fn bajar(
        &self,
        direccion: &str,
        salida: &Path,
        prefijo: &str,
        extension: &str,
        ctx: &Contexto,
    ) -> Resultado<PathBuf> {
        let url = Url::parse(direccion)
            .map_err(|_| Error::nuevo("La nube devolvió una dirección no válida."))?;
        if url.scheme() != self.base.scheme()
            || url.host_str() != self.base.host_str()
            || url.port_or_known_default() != self.base.port_or_known_default()
        {
            return Err(Error::nuevo(
                "La nube devolvió un archivo en otro servidor y no se descargó.",
            ));
        }
        let extension = Path::new(url.path())
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| ["png", "jpg", "jpeg", "webp", "mp4", "webm"].contains(e))
            .unwrap_or(extension)
            .to_string();
        ctx.progreso(Some(0.9), "Descargando el resultado…");
        let r = self.enviar(self.cliente.get(url), ctx).await?;
        let mut flujo = r.bytes_stream();
        let mut bytes = Vec::new();
        while let Some(t) = flujo.next().await {
            bytes.extend_from_slice(&t?);
            if bytes.len() > 500 << 20 {
                return Err(Error::nuevo("El archivo de la nube es demasiado grande."));
            }
        }
        std::fs::create_dir_all(salida)?;
        let destino = nombre_libre(salida, prefijo, &extension);
        std::fs::write(&destino, bytes)?;
        Ok(destino)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::{carpeta, servidor, Pedido, Respuesta};

    /// Un espacio de mentira cuyo resultado está en `archivo`.
    async fn probar(evento: &'static str, archivo: Option<&'static str>) -> Resultado<PathBuf> {
        let puesto = std::sync::Arc::new(std::sync::OnceLock::<String>::new());
        let base = puesto.clone();
        let s = servidor(move |p: &Pedido| {
            let base = base.get().cloned().unwrap_or_default();
            Respuesta::bien(match p.ruta.as_str() {
                "/gradio_api/call/infer" => br#"{"event_id":"abc"}"#.to_vec(),
                "/gradio_api/call/infer/abc" => {
                    let url = archivo.map_or(format!("{base}/f/x.webp"), String::from);
                    format!("event: {evento}\ndata: {}\n\n", match evento {
                        "complete" => json!([{"url": url}, 7]).to_string(),
                        _ => "null".to_string(),
                    })
                    .into_bytes()
                }
                _ => b"imagen".to_vec(),
            })
        })
        .await;
        puesto.set(s.base.clone()).unwrap();
        let mut n = Nube::nueva("");
        n.imagen = s.base.clone();
        n.imagen("faro", 7, 1024, 1024, &carpeta("nube"), &Contexto::suelto())
            .await
    }

    #[tokio::test]
    async fn imagen_cuota_y_otro_servidor() {
        let r = probar("complete", None).await.unwrap();
        assert_eq!(std::fs::read(&r).unwrap(), b"imagen");
        assert_eq!(r.extension().unwrap(), "webp");
        let e = probar("error", None).await.unwrap_err().to_string();
        assert!(e.contains("cuota"), "{e}");
        let e = probar("complete", Some("http://otro.ejemplo/x.png"))
            .await
            .unwrap_err()
            .to_string();
        assert!(e.contains("otro servidor"), "{e}");
    }
}
