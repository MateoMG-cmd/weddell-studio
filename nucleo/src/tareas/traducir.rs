//! Traducir con un modelo en llama-server, solo en 127.0.0.1.

use std::time::Duration;

use serde_json::json;

use super::Entorno;
use crate::catalogo::{Aceleracion, Modelo};
use crate::motores::{
    avisos_iniciales, clave_aleatoria, comando, con_procesador, instalados, puerto_libre, relativa,
    seguir_con_respaldo, Servidor, Temporal,
};
use crate::trabajos::Contexto;
use crate::{Error, Resultado};

/// Nombre del idioma en inglés, como lo espera el modelo.
pub fn idioma_en_ingles(codigo: &str) -> Option<&'static str> {
    Some(match codigo {
        "es" => "Spanish",
        "en" => "English",
        "pt" => "Portuguese",
        "fr" => "French",
        "de" => "German",
        "it" => "Italian",
        "ja" => "Japanese",
        "ko" => "Korean",
        "zh" => "Chinese",
        "ru" => "Russian",
        "ar" => "Arabic",
        "hi" => "Hindi",
        "tr" => "Turkish",
        "nl" => "Dutch",
        "pl" => "Polish",
        _ => return None,
    })
}

pub struct Traductor {
    servidor: Servidor,
}

impl Traductor {
    /// Arranca el servidor; si la tarjeta falla, con el procesador.
    pub async fn arrancar(
        env: &Entorno,
        modelo: &Modelo,
        avisos: &mut Vec<String>,
        ctx: &Contexto,
    ) -> Resultado<Traductor> {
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
        avisos.extend(avisos_iniciales(&env.equipo));
        if motores.is_empty() {
            return Err(Error::nuevo("Falta el motor de traducción. Vuelve a descargar la IA."));
        }
        let temporal = Temporal::nueva(&env.rutas)?;
        let ruta = relativa(temporal.ruta(), &env.rutas.archivo_modelo(principal));
        for (i, motor) in motores.iter().enumerate() {
            ctx.progreso(None, "Cargando el traductor…");
            let (puerto, clave) = (puerto_libre()?, clave_aleatoria());
            let mut c = comando(&motor.programa);
            c.current_dir(temporal.ruta())
                .arg("-m")
                .arg(&ruta)
                .args(["--host", "127.0.0.1", "-c", "4096", "--port"])
                .arg(puerto.to_string())
                // Por variable, para que no se vea en la lista de procesos.
                .env("LLAMA_API_KEY", &clave);
            if motor.aceleracion == Aceleracion::Cpu {
                c.args(["-ngl", "0"]);
            }
            match Servidor::arrancar(c, puerto, clave, "El traductor", &env.rutas, ctx).await {
                Ok(servidor) => return Ok(Traductor { servidor }),
                Err(e) => seguir_con_respaldo(e, i + 1 < motores.len(), avisos, ctx)?,
            }
        }
        Err(Error::nuevo("No se pudo arrancar el traductor."))
    }

    pub async fn traducir(&self, texto: &str, destino: &str, ctx: &Contexto) -> Resultado<String> {
        let idioma = idioma_en_ingles(destino)
            .ok_or_else(|| Error::nuevo("No se sabe traducir a ese idioma."))?;
        let pedido = json!({
            "messages": [{"role": "user", "content": format!(
                "Translate the following text into {idioma}. Note that you should only output the translated result without any additional explanation:\n{texto}"
            )}],
            "temperature": 0.7,
            "top_p": 0.6,
            "top_k": 20,
            "repeat_penalty": 1.05,
            "max_tokens": 1024,
        });
        let s = &self.servidor;
        let envio = s
            .cliente
            .post(format!("{}/v1/chat/completions", s.base))
            .bearer_auth(&s.clave)
            .header("Content-Type", "application/json")
            .body(pedido.to_string())
            .timeout(Duration::from_secs(600))
            .send();
        let respuesta = tokio::select! {
            _ = ctx.al_cancelar() => return Err(Error::Cancelado),
            r = envio => r?,
        };
        if !respuesta.status().is_success() {
            return Err(Error::nuevo(format!(
                "El traductor respondió con el error {}.",
                respuesta.status().as_u16()
            )));
        }
        let v: serde_json::Value = serde_json::from_slice(&respuesta.bytes().await?)?;
        v["choices"][0]["message"]["content"]
            .as_str()
            .map(|t| t.trim().to_string())
            .ok_or_else(|| Error::nuevo("El traductor no devolvió texto."))
    }

    pub async fn cerrar(self) {
        self.servidor.cerrar().await;
    }
}
