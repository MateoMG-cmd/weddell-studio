//! Descargas reanudables, instalación de motores y borrado de modelos.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::header::{self, HeaderMap};
use reqwest::{redirect, StatusCode, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::sync::OwnedMutexGuard;

use crate::catalogo::{variantes_necesarias, Archivo, Catalogo, Modelo, Motor, Variante};
use crate::equipo::{disco_libre, Equipo};
use crate::motores::{ffmpeg, ffmpeg_del_sistema};
use crate::rutas::{escribir_seguro, Rutas};
use crate::trabajos::Contexto;
use crate::{Error, Resultado};

pub use crate::catalogo::variante_para;

/// Disco que se deja libre además de lo que se baja.
const MARGEN: u64 = 256 << 20;
/// Sin recibir nada durante este tiempo se da la conexión por cortada.
const SIN_DATOS: Duration = Duration::from_secs(60);

enum Fallo {
    Reintentar(Error),
    Final(Error),
}

impl<E: Into<Error>> From<E> for Fallo {
    fn from(e: E) -> Self {
        Fallo::Final(e.into())
    }
}

fn reintentar(mensaje: &str) -> Fallo {
    Fallo::Reintentar(Error::nuevo(mensaje))
}

fn fin(mensaje: impl Into<String>) -> Fallo {
    Fallo::Final(Error::nuevo(mensaje))
}

/// Lo que hay que recordar de un `.part` para poder seguirlo.
#[derive(Default, Serialize, Deserialize)]
struct Apunte {
    etag: Option<String>,
    sha256: Option<String>,
}

pub struct Descargador {
    cliente: reqwest::Client,
    token_hf: String,
    /// Únicos sitios (`host` o `host:puerto`) que reciben el token.
    hosts_hf: Vec<String>,
    solo_https: bool,
    intentos: u32,
    espera: Duration,
    libre: fn(&Path) -> Option<u64>,
}

impl Descargador {
    pub fn nuevo(token_hf: &str) -> Resultado<Descargador> {
        let cliente = reqwest::Client::builder()
            // Las redirecciones se siguen a mano: ver `pedir`.
            .redirect(redirect::Policy::none())
            .connect_timeout(Duration::from_secs(30))
            .user_agent("WeddellRustudio/2")
            .build()?;
        Ok(Descargador {
            cliente,
            token_hf: token_hf.trim().to_string(),
            hosts_hf: vec!["huggingface.co".to_string()],
            solo_https: true,
            intentos: 6,
            espera: Duration::from_secs(1),
            libre: disco_libre,
        })
    }

    /// Solo para servidores de prueba.
    pub(crate) fn permitir_http(&mut self) {
        self.solo_https = false;
    }

    /// Baja un archivo a `destino`, siguiendo por donde iba si ya había un `.part`.
    /// `avance` recibe los bytes que hay en disco.
    pub async fn archivo(
        &self,
        archivo: &Archivo,
        destino: &Path,
        ctx: &Contexto,
        avance: &(dyn Fn(u64) + Send + Sync),
    ) -> Resultado<()> {
        let _candado = candado(destino, ctx).await?;
        if completo(destino, archivo.bytes) {
            avance(std::fs::metadata(destino)?.len());
            return Ok(());
        }
        if let Some(padre) = destino.parent() {
            std::fs::create_dir_all(padre)?;
        }
        let parcial = con_sufijo(destino, ".part");
        let apunte = con_sufijo(destino, ".part.json");
        let mut fallos = 0;
        loop {
            let antes = tamano(&parcial);
            match self.intento(archivo, &parcial, &apunte, ctx, avance).await {
                Ok(()) => break,
                Err(Fallo::Final(e)) => return Err(e),
                Err(Fallo::Reintentar(e)) => {
                    if tamano(&parcial) > antes {
                        fallos = 0;
                    }
                    fallos += 1;
                    if fallos >= self.intentos {
                        return Err(e);
                    }
                    ctx.progreso(None, "Se cortó la conexión. Reintentando…");
                    let pausa = self.espera * (1 << (fallos - 1).min(5));
                    tokio::select! {
                        _ = ctx.al_cancelar() => return Err(Error::Cancelado),
                        _ = tokio::time::sleep(pausa) => {}
                    }
                }
            }
        }
        std::fs::rename(&parcial, destino)?;
        let _ = std::fs::remove_file(&apunte);
        Ok(())
    }

    async fn intento(
        &self,
        archivo: &Archivo,
        parcial: &Path,
        ruta_apunte: &Path,
        ctx: &Contexto,
        avance: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<(), Fallo> {
        let mut apunte: Apunte = std::fs::read(ruta_apunte)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut hay = tamano(parcial);
        // Sin etag ni sha256 no hay forma de saber si el trozo sigue valiendo.
        let sin_control =
            apunte.etag.is_none() && apunte.sha256.is_none() && archivo.sha256.is_none();
        if hay > 0 && (sin_control || (archivo.bytes > 0 && hay > archivo.bytes)) {
            std::fs::remove_file(parcial)?;
            hay = 0;
        }
        if archivo.bytes > 0 && hay == archivo.bytes {
            return verificar(archivo, parcial, ruta_apunte, &apunte, ctx).await;
        }

        let (respuesta, sha_hf) = self
            .pedir(&archivo.url, hay, apunte.etag.as_deref(), ctx)
            .await?;
        let estado = respuesta.status();
        let cabeceras = respuesta.headers();
        let total = match estado {
            StatusCode::PARTIAL_CONTENT => {
                let rango = texto(cabeceras, "content-range").and_then(leer_rango);
                match rango {
                    Some((inicio, total)) if inicio == hay => total,
                    _ => {
                        let _ = std::fs::remove_file(parcial);
                        return Err(reintentar("El servidor respondió de forma inesperada."));
                    }
                }
            }
            // El servidor ignora Range (o el archivo cambió): de nuevo.
            StatusCode::OK => {
                hay = 0;
                apunte = Apunte::default();
                respuesta.content_length()
            }
            StatusCode::RANGE_NOT_SATISFIABLE => {
                let _ = std::fs::remove_file(parcial);
                return Err(reintentar("No se pudo seguir la descarga."));
            }
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                return Err(fin(
                    "No hay permiso para bajar este archivo. Si es de Hugging Face, acepta sus condiciones en su página y pon tu token en Ajustes.",
                ));
            }
            StatusCode::NOT_FOUND => {
                return Err(fin("El archivo ya no está en esa dirección."));
            }
            StatusCode::REQUEST_TIMEOUT | StatusCode::TOO_MANY_REQUESTS => {
                return Err(reintentar("El servidor está ocupado. Prueba más tarde."));
            }
            s if s.is_server_error() => {
                return Err(reintentar("El servidor está fallando. Prueba más tarde."));
            }
            s => return Err(fin(format!("El servidor respondió con el error {}.", s.as_u16()))),
        };
        if let Some(total) = total {
            if archivo.bytes > 0 && total != archivo.bytes {
                let _ = std::fs::remove_file(parcial);
                return Err(fin(
                    "El archivo del servidor no es el que se esperaba (cambió de tamaño). Actualiza Weddell Rustudio.",
                ));
            }
        }
        let esperado = total.unwrap_or(archivo.bytes);
        comprobar_espacio(self.libre, parcial, esperado.saturating_sub(hay))?;

        // Un etag débil no sirve para If-Range.
        if let Some(etag) = texto(cabeceras, "etag").filter(|e| !e.starts_with("W/")) {
            apunte.etag = Some(etag.to_string());
        }
        if sha_hf.is_some() {
            apunte.sha256 = sha_hf;
        }
        escribir_seguro(ruta_apunte, &serde_json::to_vec(&apunte)?)?;

        let mut salida = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(hay > 0)
            .truncate(hay == 0)
            .open(parcial)
            .await?;
        let mut trozos = respuesta.bytes_stream();
        let recibido: Result<(), Fallo> = loop {
            let trozo = tokio::select! {
                _ = ctx.al_cancelar() => break Err(Fallo::Final(Error::Cancelado)),
                t = tokio::time::timeout(SIN_DATOS, trozos.next()) => t,
            };
            match trozo {
                Ok(Some(Ok(bytes))) => {
                    if let Err(e) = salida.write_all(&bytes).await {
                        break Err(e.into());
                    }
                    hay += bytes.len() as u64;
                    if archivo.bytes > 0 && hay > archivo.bytes {
                        break Err(fin("El servidor envió más datos de los esperados."));
                    }
                    avance(hay);
                }
                Ok(None) => break Ok(()),
                _ => break Err(reintentar("Se cortó la conexión a mitad de la descarga.")),
            }
        };
        // Siempre se vuelca: lo recibido sirve para seguir después.
        salida.flush().await?;
        drop(salida);
        recibido?;
        if hay < esperado {
            return Err(reintentar("Se cortó la conexión a mitad de la descarga."));
        }
        verificar(archivo, parcial, ruta_apunte, &apunte, ctx).await
    }

    /// Pide la dirección siguiendo las redirecciones. El token solo va a
    /// Hugging Face, nunca al servidor al que redirige. Devuelve además el
    /// sha256 que anuncia Hugging Face en su primera respuesta.
    async fn pedir(
        &self,
        direccion: &str,
        desde: u64,
        etag: Option<&str>,
        ctx: &Contexto,
    ) -> Result<(reqwest::Response, Option<String>), Fallo> {
        let mut url = Url::parse(direccion).map_err(|_| fin("La dirección no es válida."))?;
        let mut sha = None;
        for salto in 0..10 {
            if self.solo_https && url.scheme() != "https" {
                return Err(fin("Solo se permiten descargas seguras (https)."));
            }
            let es_hf = self.es_hf(&url);
            let mut pedido = self.cliente.get(url.clone());
            if desde > 0 {
                pedido = pedido.header(header::RANGE, format!("bytes={desde}-"));
                if let Some(etag) = etag {
                    pedido = pedido.header(header::IF_RANGE, etag);
                }
            }
            if es_hf && !self.token_hf.is_empty() {
                pedido = pedido.bearer_auth(&self.token_hf);
            }
            let respuesta = tokio::select! {
                _ = ctx.al_cancelar() => return Err(Fallo::Final(Error::Cancelado)),
                r = tokio::time::timeout(SIN_DATOS, pedido.send()) => r,
            };
            let respuesta = match respuesta {
                Ok(Ok(r)) => r,
                Ok(Err(e)) => return Err(Fallo::Reintentar(e.into())),
                Err(_) => return Err(reintentar("El servidor no responde.")),
            };
            if salto == 0 && es_hf {
                sha = texto(respuesta.headers(), "x-linked-etag").and_then(como_sha256);
            }
            if !respuesta.status().is_redirection() {
                return Ok((respuesta, sha));
            }
            url = texto(respuesta.headers(), "location")
                .and_then(|l| url.join(l).ok())
                .ok_or_else(|| fin("El servidor redirigió sin decir a dónde."))?;
        }
        Err(fin("El servidor redirige demasiadas veces."))
    }

    fn es_hf(&self, url: &Url) -> bool {
        let Some(host) = url.host_str() else {
            return false;
        };
        let sitio = match url.port() {
            Some(p) => format!("{host}:{p}"),
            None => host.to_string(),
        };
        self.hosts_hf.contains(&sitio)
    }

    /// Baja un modelo con todo lo que necesita: su motor (la variante para la
    /// tarjeta y la de procesador como respaldo) y sus archivos.
    pub async fn modelo(
        &self,
        rutas: &Rutas,
        catalogo: &Catalogo,
        id: &str,
        equipo: &Equipo,
        ctx: &Contexto,
    ) -> Resultado<()> {
        let modelo = buscar(catalogo, id)?;
        let motores = motores_necesarios(catalogo, modelo, equipo)?;
        for a in modelo.archivos.iter().filter(|a| a.es_local()) {
            if !rutas.archivo_modelo(a).is_file() {
                return Err(Error::nuevo(format!(
                    "No se encuentra tu archivo {}. ¿Lo moviste o lo borraste?",
                    a.destino
                )));
            }
        }
        let pendientes: Vec<(&Motor, &Variante)> = motores
            .iter()
            .flat_map(|(m, v)| v.iter().map(move |v| (*m, *v)))
            .filter(|(m, v)| !motor_instalado(rutas, m, v))
            .collect();
        let remotos: Vec<&Archivo> = modelo.archivos.iter().filter(|a| !a.es_local()).collect();
        let falta = falta_para(rutas, catalogo, modelo, equipo);
        self.bajar(rutas, pendientes, remotos, falta, ctx).await
    }

    /// Instala solo FFmpeg, con las mismas garantías que un modelo.
    pub async fn ffmpeg(
        &self,
        rutas: &Rutas,
        catalogo: &Catalogo,
        equipo: &Equipo,
        ctx: &Contexto,
    ) -> Resultado<()> {
        if ffmpeg_del_sistema().is_some() {
            return Ok(());
        }
        let (motor, variantes) = motor_ffmpeg(catalogo, equipo)?;
        let pendientes: Vec<(&Motor, &Variante)> = variantes
            .iter()
            .map(|v| (motor, *v))
            .filter(|(m, v)| !motor_instalado(rutas, m, v))
            .collect();
        let falta = falta_ffmpeg(rutas, catalogo, equipo);
        self.bajar(rutas, pendientes, Vec::new(), falta, ctx).await
    }

    /// Instala los motores y baja los archivos, con un solo progreso. `falta`
    /// son los bytes que quedan por bajar.
    async fn bajar(
        &self,
        rutas: &Rutas,
        pendientes: Vec<(&Motor, &Variante)>,
        remotos: Vec<&Archivo>,
        falta: u64,
        ctx: &Contexto,
    ) -> Resultado<()> {
        let bytes_motor: u64 = pendientes
            .iter()
            .flat_map(|(_, v)| &v.archivos)
            .map(|a| a.bytes)
            .sum();
        let total = bytes_motor + remotos.iter().map(|a| a.bytes).sum::<u64>();
        // El motor ocupa además su contenido ya descomprimido.
        comprobar_espacio(self.libre, &rutas.modelos(), falta + bytes_motor * 2)?;

        let mut hecho = 0;
        let informar = |bytes: u64| {
            let parte = (total > 0).then(|| (bytes as f64 / total as f64) as f32);
            let gib = |b: u64| b as f64 / (1u64 << 30) as f64;
            ctx.progreso(
                parte,
                format!("Descargando: {:.2} de {:.2} GB", gib(bytes), gib(total)),
            );
        };
        for (motor, v) in pendientes {
            self.instalar_motor(rutas, motor, v, ctx, &|b| informar(hecho + b))
                .await?;
            hecho += v.archivos.iter().map(|a| a.bytes).sum::<u64>();
        }
        for a in remotos {
            let destino = rutas.archivo_modelo(a);
            if a.rol == "paquete" {
                self.paquete(a, &destino, ctx, &|b| informar(hecho + b))
                    .await?;
                hecho += a.bytes;
                continue;
            }
            self.archivo(a, &destino, ctx, &|b| informar(hecho + b))
                .await?;
            hecho += a.bytes;
        }
        Ok(())
    }

    /// Baja un paquete de modelo y lo descomprime junto a él.
    async fn paquete(
        &self,
        archivo: &Archivo,
        destino: &Path,
        ctx: &Contexto,
        avance: &(dyn Fn(u64) + Send + Sync),
    ) -> Resultado<()> {
        let carpeta = carpeta_de_paquete(destino);
        if carpeta.join(".listo").is_file() {
            return Ok(());
        }
        self.archivo(archivo, destino, ctx, avance).await?;
        ctx.progreso(None, "Preparando la IA…");
        let _candado = candado(&carpeta, ctx).await?;
        let temporal = con_sufijo(&carpeta, ".tmp");
        quitar_carpeta(&temporal)?;
        let (desde, hacia) = (destino.to_path_buf(), temporal.clone());
        tokio::task::spawn_blocking(move || extraer(&desde, &hacia))
            .await
            .map_err(|_| Error::nuevo("No se pudo descomprimir la IA."))??;
        std::fs::write(temporal.join(".listo"), "")?;
        quitar_carpeta(&carpeta)?;
        std::fs::rename(&temporal, &carpeta)?;
        let _ = std::fs::remove_file(destino);
        Ok(())
    }

    async fn instalar_motor(
        &self,
        rutas: &Rutas,
        motor: &Motor,
        variante: &Variante,
        ctx: &Contexto,
        avance: &(dyn Fn(u64) + Send + Sync),
    ) -> Resultado<()> {
        let carpeta = rutas.motor(&motor.id, variante.aceleracion);
        let _candado = candado(&carpeta, ctx).await?;
        if motor_instalado(rutas, motor, variante) {
            return Ok(());
        }
        let temporal = con_sufijo(&carpeta, ".tmp");
        quitar_carpeta(&temporal)?;
        let mut paquetes = Vec::new();
        let mut hecho = 0;
        for a in &variante.archivos {
            let paquete = rutas.motores().join("descargas").join(&a.destino);
            self.archivo(a, &paquete, ctx, &|b| avance(hecho + b))
                .await?;
            hecho += a.bytes;
            paquetes.push(paquete);
        }
        ctx.progreso(None, "Preparando el motor…");
        let (desde, hacia) = (paquetes.clone(), temporal.clone());
        tokio::task::spawn_blocking(move || desde.iter().try_for_each(|p| extraer(p, &hacia)))
            .await
            .map_err(|_| Error::nuevo("No se pudo descomprimir el motor."))??;
        let Some(programa) = buscar_archivo(&temporal, &variante.ejecutable) else {
            return Err(Error::nuevo(format!(
                "El motor descargado no trae el programa {}.",
                variante.ejecutable
            )));
        };
        dar_permiso(&programa)?;
        juntar_bibliotecas(&temporal, &programa)?;
        // Solo a lo que acaba de bajar la app, con su sha256 ya comprobado.
        quitar_cuarentena(&temporal);
        std::fs::write(temporal.join(".listo"), &motor.version)?;
        quitar_carpeta(&carpeta)?;
        std::fs::rename(&temporal, &carpeta)?;
        for p in paquetes {
            let _ = std::fs::remove_file(p);
        }
        Ok(())
    }
}

fn buscar<'a>(catalogo: &'a Catalogo, id: &str) -> Resultado<&'a Modelo> {
    catalogo
        .modelo(id)
        .ok_or_else(|| Error::nuevo("Esa IA ya no está en la biblioteca."))
}

/// Los motores que hay que instalar para un modelo, cada uno con sus
/// variantes. Falla si alguno no existe para este sistema.
pub fn motores_necesarios<'a>(
    catalogo: &'a Catalogo,
    modelo: &Modelo,
    equipo: &Equipo,
) -> Resultado<Vec<(&'a Motor, Vec<&'a Variante>)>> {
    let mut lista = Vec::new();
    for id in std::iter::once(&modelo.motor).chain(&modelo.auxiliares) {
        let motor = catalogo
            .motor(id)
            .ok_or_else(|| Error::nuevo("Esa IA necesita un motor que no está disponible."))?;
        // Si el equipo ya tiene ffmpeg, se usa el suyo.
        if motor.integrado || (motor.id == "ffmpeg" && ffmpeg_del_sistema().is_some()) {
            continue;
        }
        lista.push((motor, variantes_de(motor, equipo)?));
    }
    Ok(lista)
}

/// Las variantes de un motor para este equipo; falla si no hay ninguna.
fn variantes_de<'a>(motor: &'a Motor, equipo: &Equipo) -> Resultado<Vec<&'a Variante>> {
    let variantes = variantes_necesarias(motor, equipo);
    if variantes.is_empty() {
        return Err(Error::nuevo(format!(
            "{} todavía no está disponible para tu sistema.",
            motor.nombre
        )));
    }
    Ok(variantes)
}

fn motor_ffmpeg<'a>(
    catalogo: &'a Catalogo,
    equipo: &Equipo,
) -> Resultado<(&'a Motor, Vec<&'a Variante>)> {
    let motor = catalogo
        .motor("ffmpeg")
        .ok_or_else(|| Error::nuevo("FFmpeg no está disponible."))?;
    Ok((motor, variantes_de(motor, equipo)?))
}

/// Bytes que hay que bajar para tener FFmpeg; 0 si ya se puede usar.
pub fn falta_ffmpeg(rutas: &Rutas, catalogo: &Catalogo, equipo: &Equipo) -> u64 {
    if ffmpeg(rutas, catalogo, equipo).is_ok() {
        return 0;
    }
    let lista = motor_ffmpeg(catalogo, equipo).into_iter().collect();
    let (total, hay) = bytes_de(rutas, lista);
    total.saturating_sub(hay)
}

/// Bytes de los motores de un modelo: (todos, ya en disco).
pub fn bytes_de_motores(
    rutas: &Rutas,
    catalogo: &Catalogo,
    modelo: &Modelo,
    equipo: &Equipo,
) -> (u64, u64) {
    let motores = motores_necesarios(catalogo, modelo, equipo).unwrap_or_default();
    bytes_de(rutas, motores)
}

fn bytes_de(rutas: &Rutas, motores: Vec<(&Motor, Vec<&Variante>)>) -> (u64, u64) {
    let (mut total, mut hay) = (0, 0);
    for (motor, variantes) in motores {
        for v in variantes {
            let instalado = motor_instalado(rutas, motor, v);
            for a in &v.archivos {
                total += a.bytes;
                hay += if instalado {
                    a.bytes
                } else {
                    en_disco(&rutas.motores().join("descargas").join(&a.destino), a)
                };
            }
        }
    }
    (total, hay)
}

/// Archivos del modelo y motores, todo instalado.
pub fn listo_para_usar(rutas: &Rutas, catalogo: &Catalogo, modelo: &Modelo, equipo: &Equipo) -> bool {
    modelo_instalado(rutas, modelo)
        && motores_necesarios(catalogo, modelo, equipo).is_ok_and(|l| {
            l.iter()
                .all(|(m, vs)| vs.iter().all(|v| motor_instalado(rutas, m, v)))
        })
}

/// Carpeta donde queda un paquete descomprimido.
pub fn carpeta_de_paquete(paquete: &Path) -> PathBuf {
    let texto = paquete.to_string_lossy();
    [".tar.bz2", ".tar.gz", ".tar.xz", ".tgz", ".zip"]
        .iter()
        .find_map(|e| texto.strip_suffix(e))
        .map_or_else(|| con_sufijo(paquete, ".d"), PathBuf::from)
}

fn archivo_completo(rutas: &Rutas, a: &Archivo) -> bool {
    let ruta = rutas.archivo_modelo(a);
    if a.rol == "paquete" {
        carpeta_de_paquete(&ruta).join(".listo").is_file()
    } else {
        completo(&ruta, a.bytes)
    }
}

fn en_disco_modelo(rutas: &Rutas, a: &Archivo) -> u64 {
    if archivo_completo(rutas, a) {
        a.bytes
    } else {
        en_disco(&rutas.archivo_modelo(a), a)
    }
}

/// El programa del motor, si esa variante está instalada.
pub fn ejecutable(rutas: &Rutas, motor: &Motor, variante: &Variante) -> Option<PathBuf> {
    let carpeta = rutas.motor(&motor.id, variante.aceleracion);
    let version = std::fs::read_to_string(carpeta.join(".listo")).ok()?;
    if version.trim() != motor.version {
        return None;
    }
    buscar_archivo(&carpeta, &variante.ejecutable)
}

pub fn motor_instalado(rutas: &Rutas, motor: &Motor, variante: &Variante) -> bool {
    ejecutable(rutas, motor, variante).is_some()
}

/// Si están todos los archivos del modelo (el motor se comprueba aparte).
pub fn modelo_instalado(rutas: &Rutas, modelo: &Modelo) -> bool {
    modelo.archivos.iter().all(|a| archivo_completo(rutas, a))
}

/// Bytes de los archivos del modelo que ya hay en disco, incluidos los parciales.
pub fn bytes_descargados(rutas: &Rutas, modelo: &Modelo) -> u64 {
    modelo
        .archivos
        .iter()
        .map(|a| en_disco_modelo(rutas, a))
        .sum()
}

/// Bytes que faltan por bajar (archivos y motores).
pub fn falta_para(rutas: &Rutas, catalogo: &Catalogo, modelo: &Modelo, equipo: &Equipo) -> u64 {
    let archivos: u64 = modelo
        .archivos
        .iter()
        .filter(|a| !a.es_local())
        .map(|a| a.bytes.saturating_sub(en_disco_modelo(rutas, a)))
        .sum();
    let (total, hay) = bytes_de_motores(rutas, catalogo, modelo, equipo);
    archivos + total.saturating_sub(hay)
}

/// Borra los archivos de un modelo que no use ningún otro instalado ni ninguno
/// de los que se están bajando (`descargando`, por id). Los archivos propios
/// del usuario no se tocan.
pub fn borrar_modelo(
    rutas: &Rutas,
    catalogo: &Catalogo,
    id: &str,
    descargando: &[String],
) -> Resultado<()> {
    let modelo = catalogo
        .modelo(id)
        .ok_or_else(|| Error::nuevo("Esa IA ya no está en la biblioteca."))?;
    if descargando.iter().any(|d| d == id) {
        return Err(Error::nuevo(
            "Esa IA se está descargando. Pausa o cancela la descarga primero.",
        ));
    }
    let en_uso: Vec<&str> = catalogo
        .modelos
        .iter()
        .filter(|m| m.id != id && (descargando.contains(&m.id) || modelo_instalado(rutas, m)))
        .flat_map(|m| &m.archivos)
        .map(|a| a.destino.as_str())
        .collect();
    for a in &modelo.archivos {
        if a.es_local()
            || Path::new(&a.destino).is_absolute()
            || en_uso.contains(&a.destino.as_str())
        {
            continue;
        }
        let ruta = rutas.archivo_modelo(a);
        if a.rol == "paquete" {
            quitar_carpeta(&carpeta_de_paquete(&ruta))?;
        }
        for sobra in [
            con_sufijo(&ruta, ".part"),
            con_sufijo(&ruta, ".part.json"),
            ruta.clone(),
        ] {
            match std::fs::remove_file(&sobra) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        // Solo desaparece si queda vacía.
        if let Some(padre) = ruta.parent().filter(|p| *p != rutas.modelos()) {
            let _ = std::fs::remove_dir(padre);
        }
    }
    Ok(())
}

async fn verificar(
    archivo: &Archivo,
    parcial: &Path,
    ruta_apunte: &Path,
    apunte: &Apunte,
    ctx: &Contexto,
) -> Result<(), Fallo> {
    let Some(esperado) = archivo.sha256.clone().or_else(|| apunte.sha256.clone()) else {
        return Ok(());
    };
    ctx.progreso(None, "Comprobando la descarga…");
    let ruta = parcial.to_path_buf();
    let real = tokio::task::spawn_blocking(move || sha256_de(&ruta))
        .await
        .map_err(|_| fin("No se pudo comprobar la descarga."))??;
    if !real.eq_ignore_ascii_case(&esperado) {
        let _ = std::fs::remove_file(parcial);
        let _ = std::fs::remove_file(ruta_apunte);
        return Err(fin(
            "El archivo llegó dañado y se ha borrado. Vuelve a descargarlo.",
        ));
    }
    Ok(())
}

pub(crate) fn sha256_de(ruta: &Path) -> std::io::Result<String> {
    let mut suma = Sha256::new();
    std::io::copy(&mut std::fs::File::open(ruta)?, &mut suma)?;
    Ok(suma.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn texto<'a>(cabeceras: &'a HeaderMap, nombre: &str) -> Option<&'a str> {
    cabeceras.get(nombre)?.to_str().ok()
}

/// `bytes 100-199/200` -> (100, Some(200)).
fn leer_rango(valor: &str) -> Option<(u64, Option<u64>)> {
    let (rango, total) = valor.strip_prefix("bytes ")?.split_once('/')?;
    let inicio = rango.split_once('-')?.0.parse().ok()?;
    Some((inicio, total.parse().ok()))
}

fn como_sha256(etag: &str) -> Option<String> {
    let t = etag.trim_start_matches("W/").trim_matches('"');
    (t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())).then(|| t.to_lowercase())
}

fn comprobar_espacio(libre: fn(&Path) -> Option<u64>, ruta: &Path, falta: u64) -> Resultado<()> {
    if falta == 0 {
        return Ok(());
    }
    match libre(ruta) {
        Some(hay) if hay < falta.saturating_add(MARGEN) => {
            let gib = |b: u64| b as f64 / (1u64 << 30) as f64;
            Err(Error::nuevo(format!(
                "No hay espacio suficiente en el disco: hacen falta {:.1} GB y quedan {:.1} GB.",
                gib(falta + MARGEN),
                gib(hay)
            )))
        }
        _ => Ok(()),
    }
}

fn tamano(ruta: &Path) -> u64 {
    std::fs::metadata(ruta).map_or(0, |m| m.len())
}

fn completo(ruta: &Path, bytes: u64) -> bool {
    std::fs::metadata(ruta).is_ok_and(|m| m.is_file() && (bytes == 0 || m.len() == bytes))
}

fn en_disco(ruta: &Path, a: &Archivo) -> u64 {
    if completo(ruta, a.bytes) {
        tamano(ruta)
    } else {
        tamano(&con_sufijo(ruta, ".part")).min(a.bytes)
    }
}

fn con_sufijo(ruta: &Path, sufijo: &str) -> PathBuf {
    let mut s = ruta.as_os_str().to_owned();
    s.push(sufijo);
    PathBuf::from(s)
}

/// Un candado por destino, para que dos descargas no se pisen.
async fn candado(destino: &Path, ctx: &Contexto) -> Resultado<OwnedMutexGuard<()>> {
    type Candados = Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>;
    static CANDADOS: OnceLock<Candados> = OnceLock::new();
    let uno = CANDADOS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(destino.to_path_buf())
        .or_default()
        .clone();
    tokio::select! {
        _ = ctx.al_cancelar() => Err(Error::Cancelado),
        g = uno.lock_owned() => Ok(g),
    }
}

fn quitar_carpeta(carpeta: &Path) -> Resultado<()> {
    match std::fs::remove_dir_all(carpeta) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Busca el programa en la carpeta o en sus subcarpetas.
fn buscar_archivo(carpeta: &Path, nombre: &str) -> Option<PathBuf> {
    let directo = carpeta.join(nombre);
    if directo.is_file() {
        return Some(directo);
    }
    std::fs::read_dir(carpeta)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .find_map(|e| buscar_archivo(&e.path(), nombre))
}

#[cfg(unix)]
fn dar_permiso(ruta: &Path) -> Resultado<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(ruta, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

/// Las bibliotecas que vienen en otro paquete (el de CUDA para Linux) se ponen
/// junto al programa, que es donde las busca (`$ORIGIN`).
fn juntar_bibliotecas(raiz: &Path, programa: &Path) -> Resultado<()> {
    let Some(destino) = programa.parent().filter(|d| *d != raiz) else {
        return Ok(());
    };
    for carpeta in std::fs::read_dir(raiz)?.flatten().map(|e| e.path()) {
        if carpeta == destino || !carpeta.is_dir() {
            continue;
        }
        for e in std::fs::read_dir(&carpeta)?.flatten() {
            let nombre = e.file_name();
            let hacia = destino.join(&nombre);
            if nombre.to_string_lossy().contains(".so") && !hacia.exists() {
                std::fs::rename(e.path(), hacia)?;
            }
        }
    }
    Ok(())
}

/// macOS no abre sin preguntar lo que lleva la marca de «descargado de internet».
#[cfg(target_os = "macos")]
fn quitar_cuarentena(ruta: &Path) {
    use std::os::unix::ffi::OsStrExt;
    if let Ok(c) = std::ffi::CString::new(ruta.as_os_str().as_bytes()) {
        // SAFETY: las dos cadenas terminan en cero y viven durante la llamada.
        // Si el archivo no lleva la marca, devuelve un error que no importa.
        unsafe {
            libc::removexattr(c.as_ptr(), c"com.apple.quarantine".as_ptr(), libc::XATTR_NOFOLLOW);
        }
    }
    if ruta.is_symlink() {
        return;
    }
    if let Ok(entradas) = std::fs::read_dir(ruta) {
        entradas.flatten().for_each(|e| quitar_cuarentena(&e.path()));
    }
}

#[cfg(not(target_os = "macos"))]
fn quitar_cuarentena(_ruta: &Path) {}

#[cfg(not(unix))]
fn dar_permiso(_ruta: &Path) -> Resultado<()> {
    Ok(())
}

fn inseguro() -> Error {
    Error::nuevo("El paquete intenta escribir fuera de su carpeta. No se ha instalado.")
}

/// El nombre de una entrada como ruta relativa, rechazando cualquier salida.
fn ruta_dentro(nombre: &str) -> Resultado<PathBuf> {
    if nombre.starts_with(['/', '\\']) || (cfg!(windows) && nombre.contains(':')) {
        return Err(inseguro());
    }
    let mut ruta = PathBuf::new();
    for parte in nombre.split(['/', '\\']) {
        match parte {
            "" | "." => {}
            ".." => return Err(inseguro()),
            p => ruta.push(p),
        }
    }
    Ok(ruta)
}

/// Crea la carpeta de una entrada y comprueba que, de verdad, queda dentro.
fn preparar(base: &Path, relativa: &Path) -> Resultado<PathBuf> {
    let destino = base.join(relativa);
    let padre = destino.parent().ok_or_else(inseguro)?;
    std::fs::create_dir_all(padre)?;
    if !padre.canonicalize()?.starts_with(base) {
        return Err(inseguro());
    }
    if std::fs::symlink_metadata(&destino).is_ok_and(|m| m.is_symlink()) {
        std::fs::remove_file(&destino)?;
    }
    Ok(destino)
}

/// Un enlace simbólico solo vale si apunta dentro: `..` solo al principio y sin
/// pasar de la carpeta base.
fn enlazar(base: &Path, destino: &Path, apunta: &str) -> Resultado<()> {
    let padre = destino.parent().ok_or_else(inseguro)?.canonicalize()?;
    let mut hondo = padre.strip_prefix(base).map_err(|_| inseguro())?.components().count();
    let mut bajando = false;
    for c in Path::new(apunta).components() {
        match c {
            Component::CurDir => {}
            Component::Normal(_) => bajando = true,
            Component::ParentDir if !bajando && hondo > 0 => hondo -= 1,
            _ => return Err(inseguro()),
        }
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(apunta, destino)?;
    Ok(())
}

fn escribir_entrada(destino: &Path, datos: &mut dyn std::io::Read, modo: u32) -> Resultado<()> {
    let mut salida = std::fs::File::create(destino)?;
    std::io::copy(datos, &mut salida)?;
    if modo & 0o111 != 0 {
        dar_permiso(destino)?;
    }
    Ok(())
}

/// Descomprime `.zip`, `.tar.gz`, `.tar.xz` o `.tar.bz2` sin salir de `destino`.
pub fn extraer(paquete: &Path, destino: &Path) -> Resultado<()> {
    std::fs::create_dir_all(destino)?;
    let base = destino.canonicalize()?;
    let nombre = paquete
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let archivo = std::fs::File::open(paquete)?;
    if nombre.ends_with(".zip") {
        extraer_zip(archivo, &base)
    } else if nombre.ends_with(".tar.gz") || nombre.ends_with(".tgz") {
        extraer_tar(flate2::read::GzDecoder::new(archivo), &base)
    } else if nombre.ends_with(".tar.xz") {
        extraer_tar(liblzma::read::XzDecoder::new(archivo), &base)
    } else if nombre.ends_with(".tar.bz2") {
        extraer_tar(bzip2::read::BzDecoder::new(archivo), &base)
    } else if let Some(programa) = paquete.file_stem().filter(|_| nombre.ends_with(".gz")) {
        // Un solo programa comprimido (FFmpeg para Mac).
        let mut datos = flate2::read::GzDecoder::new(archivo);
        escribir_entrada(&base.join(programa), &mut datos, 0o755)
    } else {
        Err(Error::nuevo("Ese tipo de paquete no se sabe descomprimir."))
    }
}

fn zip_mal(e: zip::result::ZipError) -> Error {
    Error::nuevo(format!("El paquete está dañado (detalle: {e})."))
}

fn extraer_zip(archivo: std::fs::File, base: &Path) -> Resultado<()> {
    let mut zip = zip::ZipArchive::new(archivo).map_err(zip_mal)?;
    for i in 0..zip.len() {
        let mut entrada = zip.by_index(i).map_err(zip_mal)?;
        let relativa = ruta_dentro(entrada.name())?;
        if relativa.as_os_str().is_empty() {
            continue;
        }
        let destino = preparar(base, &relativa)?;
        let modo = entrada.unix_mode().unwrap_or(0);
        if entrada.is_dir() {
            std::fs::create_dir_all(destino)?;
        } else if modo & 0o170000 == 0o120000 {
            let mut apunta = String::new();
            std::io::Read::read_to_string(&mut entrada, &mut apunta)?;
            enlazar(base, &destino, &apunta)?;
        } else {
            escribir_entrada(&destino, &mut entrada, modo)?;
        }
    }
    Ok(())
}

fn extraer_tar(datos: impl std::io::Read, base: &Path) -> Resultado<()> {
    let mut tar = tar::Archive::new(datos);
    for entrada in tar.entries()? {
        let mut entrada = entrada?;
        let nombre = String::from_utf8_lossy(&entrada.path_bytes()).into_owned();
        let relativa = ruta_dentro(&nombre)?;
        if relativa.as_os_str().is_empty() {
            continue;
        }
        let tipo = entrada.header().entry_type();
        let apunta = entrada
            .link_name_bytes()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        let destino = preparar(base, &relativa)?;
        if tipo.is_dir() {
            std::fs::create_dir_all(destino)?;
        } else if tipo.is_symlink() {
            enlazar(base, &destino, &apunta)?;
        } else if tipo.is_hard_link() {
            let origen = base.join(ruta_dentro(&apunta)?).canonicalize()?;
            if !origen.starts_with(base) {
                return Err(inseguro());
            }
            std::fs::copy(origen, destino)?;
        } else if tipo.is_file() {
            let modo = entrada.header().mode().unwrap_or(0);
            escribir_entrada(&destino, &mut entrada, modo)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use std::io::Write;

    use super::*;
    use crate::pruebas::{carpeta, equipo, servidor, Respuesta, Servidor};

    fn de_prueba(hf: &[&Servidor]) -> Descargador {
        Descargador {
            cliente: reqwest::Client::builder()
                .redirect(redirect::Policy::none())
                .no_proxy()
                .build()
                .unwrap(),
            token_hf: "token-de-prueba".into(),
            hosts_hf: hf
                .iter()
                .map(|s| s.base.trim_start_matches("http://").to_string())
                .collect(),
            solo_https: false,
            intentos: 3,
            espera: Duration::from_millis(5),
            libre: |_| Some(u64::MAX),
        }
    }

    fn datos() -> Vec<u8> {
        (0..300_000u32).map(|i| (i % 251) as u8).collect()
    }

    fn sha(b: &[u8]) -> String {
        Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
    }

    fn archivo(url: String, b: &[u8], sha256: Option<String>) -> Archivo {
        Archivo {
            url,
            destino: "x".into(),
            bytes: b.len() as u64,
            sha256,
            rol: "modelo".into(),
        }
    }

    /// Sirve `b` respetando Range; `corte` corta las primeras `veces` respuestas.
    fn con_rango(pedido: &crate::pruebas::Pedido, b: &[u8], etag: &str) -> Respuesta {
        let desde = pedido
            .cabecera("range")
            .and_then(|r| r.strip_prefix("bytes=")?.strip_suffix('-')?.parse::<usize>().ok());
        let vale = pedido.cabecera("if-range").is_none_or(|e| e == etag);
        match desde {
            Some(d) if vale => Respuesta::nueva(206, b[d..].to_vec())
                .con("Content-Range", format!("bytes {d}-{}/{}", b.len() - 1, b.len())),
            _ => Respuesta::bien(b.to_vec()),
        }
        .con("ETag", etag)
    }

    async fn bajar(d: &Descargador, a: &Archivo, destino: &Path) -> Resultado<()> {
        d.archivo(a, destino, &Contexto::suelto(), &|_| {}).await
    }

    #[tokio::test]
    async fn reanuda_tras_un_corte_en_rutas_con_acentos() {
        let b = datos();
        let c = b.clone();
        let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let web = servidor(move |p| {
            let mut r = con_rango(p, &c, "\"v1\"");
            if n.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                r.cortar = Some(100_000);
            }
            r
        })
        .await;
        let destino = carpeta("José Núñez").join("mis modelos").join("canción.bin");
        let a = archivo(web.base.clone(), &b, Some(sha(&b)));
        bajar(&de_prueba(&[]), &a, &destino).await.unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), b);
        let p = web.pedidos();
        assert_eq!(p.len(), 2);
        assert_eq!(p[1].cabecera("range"), Some("bytes=100000-"));
        assert_eq!(p[1].cabecera("if-range"), Some("\"v1\""));
        assert!(!con_sufijo(&destino, ".part").exists());
        assert!(!con_sufijo(&destino, ".part.json").exists());
        // Ya está: no vuelve a pedir nada.
        bajar(&de_prueba(&[]), &a, &destino).await.unwrap();
        assert_eq!(web.pedidos().len(), 2);
    }

    async fn con_parcial(etag_guardado: &str, ignora_rango: bool) -> (Vec<u8>, Servidor) {
        let b = datos();
        let c = b.clone();
        let web = servidor(move |p| {
            if ignora_rango {
                Respuesta::bien(c.clone())
            } else {
                con_rango(p, &c, "\"nuevo\"")
            }
        })
        .await;
        let destino = carpeta("parcial").join("m.bin");
        // El trozo viejo es basura: solo vale si se descarta.
        std::fs::write(con_sufijo(&destino, ".part"), vec![7u8; 5000]).unwrap();
        std::fs::write(
            con_sufijo(&destino, ".part.json"),
            format!(r#"{{"etag":"\"{etag_guardado}\""}}"#),
        )
        .unwrap();
        let a = archivo(web.base.clone(), &b, None);
        bajar(&de_prueba(&[]), &a, &destino).await.unwrap();
        (std::fs::read(&destino).unwrap(), web)
    }

    #[tokio::test]
    async fn si_cambio_el_etag_empieza_de_nuevo() {
        let (bajado, web) = con_parcial("viejo", false).await;
        assert_eq!(bajado, datos());
        assert_eq!(web.pedidos()[0].cabecera("if-range"), Some("\"viejo\""));
    }

    #[tokio::test]
    async fn si_el_servidor_ignora_range_empieza_de_nuevo() {
        let (bajado, web) = con_parcial("igual", true).await;
        assert_eq!(bajado, datos());
        assert_eq!(web.pedidos()[0].cabecera("range"), Some("bytes=5000-"));
    }

    #[tokio::test]
    async fn sha256_malo_se_borra() {
        let b = datos();
        let c = b.clone();
        let web = servidor(move |_| Respuesta::bien(c.clone())).await;
        let destino = carpeta("sha").join("m.bin");
        let a = archivo(web.base.clone(), &b, Some("0".repeat(64)));
        let e = bajar(&de_prueba(&[]), &a, &destino).await.unwrap_err();
        assert!(e.to_string().contains("dañado"), "{e}");
        assert!(!destino.exists() && !con_sufijo(&destino, ".part").exists());
    }

    #[tokio::test]
    async fn cancelar_conserva_lo_bajado() {
        let b = datos();
        let c = b.clone();
        let web = servidor(move |p| {
            let mut r = con_rango(p, &c, "\"v1\"");
            r.cortar = Some(100_000);
            r.colgar = true;
            r
        })
        .await;
        let destino = carpeta("cancelar").join("m.bin");
        let a = archivo(web.base.clone(), &b, None);
        let ctx = Contexto::suelto();
        let token = ctx.token().clone();
        let d = de_prueba(&[]);
        let e = d
            .archivo(&a, &destino, &ctx, &move |n| {
                if n >= 100_000 {
                    token.cancel();
                }
            })
            .await
            .unwrap_err();
        assert_eq!(e, Error::Cancelado);
        assert_eq!(tamano(&con_sufijo(&destino, ".part")), 100_000);
        assert!(!destino.exists());
    }

    #[tokio::test]
    async fn token_solo_a_hugging_face_y_sha_de_su_cabecera() {
        let b = datos();
        for (anunciado, bien) in [(sha(&b), true), ("1".repeat(64), false)] {
            let c = b.clone();
            let cdn = servidor(move |p| con_rango(p, &c, "\"cdn\"")).await;
            let a_donde = format!("{}/blob", cdn.base);
            let hf = servidor(move |_| {
                Respuesta::nueva(302, Vec::new())
                    .con("Location", a_donde.clone())
                    .con("X-Linked-ETag", format!("\"{anunciado}\""))
            })
            .await;
            let destino = carpeta("hf").join("m.bin");
            let a = archivo(hf.base.clone(), &b, None);
            let fin = bajar(&de_prueba(&[&hf]), &a, &destino).await;
            assert_eq!(fin.is_ok(), bien, "{fin:?}");
            assert_eq!(destino.exists(), bien);
            assert_eq!(
                hf.pedidos()[0].cabecera("authorization"),
                Some("Bearer token-de-prueba")
            );
            assert_eq!(cdn.pedidos()[0].cabecera("authorization"), None);
        }
    }

    #[tokio::test]
    async fn sin_espacio_o_sin_https_no_empieza() {
        let b = datos();
        let web = servidor(|_| Respuesta::bien(datos())).await;
        let destino = carpeta("espacio").join("m.bin");
        let a = archivo(web.base.clone(), &b, None);
        let mut d = de_prueba(&[]);
        d.libre = |_| Some(1000);
        let e = bajar(&d, &a, &destino).await.unwrap_err().to_string();
        assert!(e.contains("espacio"), "{e}");
        d.solo_https = true;
        let e = bajar(&d, &a, &destino).await.unwrap_err().to_string();
        assert!(e.contains("https"), "{e}");
    }

    #[tokio::test]
    async fn dos_a_la_vez_del_mismo_archivo() {
        let b = datos();
        let web = servidor(|_| Respuesta::bien(datos())).await;
        let destino = carpeta("dos").join("m.bin");
        let a = archivo(web.base.clone(), &b, Some(sha(&b)));
        let (d1, d2) = (de_prueba(&[]), de_prueba(&[]));
        let (x, y) = tokio::join!(bajar(&d1, &a, &destino), bajar(&d2, &a, &destino));
        x.unwrap();
        y.unwrap();
        assert_eq!(web.pedidos().len(), 1);
        assert_eq!(std::fs::read(&destino).unwrap(), b);
    }

    fn zip_con(entradas: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (nombre, datos) in entradas {
            z.start_file(*nombre, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(datos).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    fn tar_con(nombre: &str, tipo: tar::EntryType, enlace: &str) -> tar::Builder<Vec<u8>> {
        let mut t = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        // A mano: la biblioteca se niega a escribir nombres con "..".
        h.as_gnu_mut().unwrap().name[..nombre.len()].copy_from_slice(nombre.as_bytes());
        h.as_gnu_mut().unwrap().linkname[..enlace.len()].copy_from_slice(enlace.as_bytes());
        h.set_entry_type(tipo);
        let cuerpo: &[u8] = if tipo.is_file() { b"hola" } else { b"" };
        h.set_size(cuerpo.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        t.append(&h, cuerpo).unwrap();
        t
    }

    fn comprimir(tar: tar::Builder<Vec<u8>>, bz2: bool) -> Vec<u8> {
        let datos = tar.into_inner().unwrap();
        if bz2 {
            let mut c = bzip2::write::BzEncoder::new(Vec::new(), Default::default());
            c.write_all(&datos).unwrap();
            c.finish().unwrap()
        } else {
            let mut c = flate2::write::GzEncoder::new(Vec::new(), Default::default());
            c.write_all(&datos).unwrap();
            c.finish().unwrap()
        }
    }

    #[test]
    fn extraer_no_sale_de_la_carpeta() {
        use tar::EntryType as T;
        let d = carpeta("extraer con acentos ñ");
        let malos: Vec<(&str, Vec<u8>)> = vec![
            ("a.zip", zip_con(&[("../fuera.txt", b"x")])),
            ("b.zip", zip_con(&[("sub/../../fuera.txt", b"x")])),
            ("c.zip", zip_con(&[("..\\fuera.txt", b"x")])),
            ("d.zip", zip_con(&[("/fuera.txt", b"x")])),
            ("e.tar.gz", comprimir(tar_con("../fuera.txt", T::Regular, ""), false)),
            ("f.tar.bz2", comprimir(tar_con("../fuera.txt", T::Regular, ""), true)),
            ("g.tar.gz", comprimir(tar_con("enlace", T::Symlink, "../.."), false)),
            ("h.tar.gz", comprimir(tar_con("enlace", T::Symlink, "a/.."), false)),
            ("i.tar.gz", comprimir(tar_con("enlace", T::Link, "../fuera.txt"), false)),
        ];
        for (nombre, contenido) in malos {
            let paquete = d.join(nombre);
            std::fs::write(&paquete, contenido).unwrap();
            assert!(extraer(&paquete, &d.join("destino")).is_err(), "{nombre}");
            assert!(!d.join("fuera.txt").exists(), "{nombre}");
        }
        for (nombre, contenido) in [
            ("ok.zip", zip_con(&[("bin/programa", b"hola")])),
            ("ok.tar.gz", comprimir(tar_con("bin/programa", T::Regular, ""), false)),
            ("ok.tar.bz2", comprimir(tar_con("bin/programa", T::Regular, ""), true)),
        ] {
            let paquete = d.join(nombre);
            std::fs::write(&paquete, contenido).unwrap();
            let destino = d.join(format!("salida {nombre}"));
            extraer(&paquete, &destino).unwrap();
            assert_eq!(std::fs::read(destino.join("bin/programa")).unwrap(), b"hola");
        }
    }

    #[test]
    fn junta_las_bibliotecas_de_otro_paquete() {
        let d = crate::pruebas::carpeta("bibliotecas");
        for r in ["llama/llama-server", "cudart/libcudart.so.12", "cudart/LICENSE"] {
            std::fs::create_dir_all(d.join(r).parent().unwrap()).unwrap();
            std::fs::write(d.join(r), "x").unwrap();
        }
        juntar_bibliotecas(&d, &d.join("llama").join("llama-server")).unwrap();
        assert!(d.join("llama/libcudart.so.12").is_file());
        assert!(d.join("cudart/LICENSE").is_file());
    }

    #[test]
    fn extrae_un_programa_comprimido_suelto() {
        let d = crate::pruebas::carpeta("gz");
        let paquete = d.join("ffmpeg-darwin-arm64.gz");
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), Default::default());
        std::io::Write::write_all(&mut gz, b"programa").unwrap();
        std::fs::write(&paquete, gz.finish().unwrap()).unwrap();
        extraer(&paquete, &d.join("motor")).unwrap();
        let programa = d.join("motor").join("ffmpeg-darwin-arm64");
        assert_eq!(std::fs::read(programa).unwrap(), b"programa");
    }

    fn catalogo_local(base: &str, paquete: &[u8], modelo: &[u8]) -> Catalogo {
        let json = serde_json::json!({
            "motores": [{"id": "mot", "nombre": "Motor", "version": "1", "licencia": "MIT", "variantes": [
                {"so": "windows", "arquitectura": "x86_64", "aceleracion": "cuda", "ejecutable": "cli.exe", "archivos": [
                    {"url": format!("{base}/gpu.zip"), "destino": "gpu.zip", "bytes": paquete.len(), "sha256": sha(paquete), "rol": "paquete"}]},
                {"so": "windows", "arquitectura": "x86_64", "aceleracion": "cpu", "ejecutable": "cli.exe", "archivos": [
                    {"url": format!("{base}/cpu.zip"), "destino": "cpu.zip", "bytes": paquete.len(), "rol": "paquete"}]}]}],
            "modelos": (["uno", "dos"]).iter().map(|id| serde_json::json!({
                "id": id, "apartado": "imagen", "nombre": id, "resumen": "", "motor": "mot", "licencia": "MIT",
                "comercial": true, "calidad": 1, "velocidad": 1, "vram_min_gb": 1, "vram_ideal_gb": 1,
                "ram_min_gb": 1, "cpu": "bien", "aceleraciones": ["cpu"], "archivos": [
                    {"url": format!("{base}/comun"), "destino": "compartidos/vae.bin", "bytes": modelo.len(), "rol": "vae"},
                    {"url": format!("{base}/{id}"), "destino": format!("{id}/m.bin"), "bytes": modelo.len(), "rol": "modelo"}]
            })).collect::<Vec<_>>()
        });
        // Sin validar: el servidor de prueba no usa https.
        serde_json::from_value(json).unwrap()
    }

    #[tokio::test]
    async fn modelo_con_su_motor_y_borrado_de_lo_compartido() {
        let paquete = zip_con(&[("cli.exe", b"programa")]);
        let p = paquete.clone();
        let web = servidor(move |x| {
            if x.ruta.ends_with(".zip") {
                Respuesta::bien(p.clone())
            } else {
                Respuesta::bien(datos())
            }
        })
        .await;
        let c = catalogo_local(&web.base, &paquete, &datos());
        let r = Rutas::nuevas(carpeta("Jürgen O'Hara & Cía").join("Mis datos"));
        let e = equipo::rtx3060();
        let d = de_prueba(&[]);
        d.modelo(&r, &c, "uno", &e, &Contexto::suelto()).await.unwrap();
        let motor = c.motor("mot").unwrap();
        for v in &motor.variantes {
            assert!(motor_instalado(&r, motor, v), "{:?}", v.aceleracion);
        }
        assert!(!r.motores().join("descargas").join("gpu.zip").exists());
        d.modelo(&r, &c, "dos", &e, &Contexto::suelto()).await.unwrap();
        // Dos paquetes, el archivo común una vez y uno propio de cada modelo.
        assert_eq!(web.pedidos().len(), 5);
        let uno = c.modelo("uno").unwrap();
        assert_eq!(falta_para(&r, &c, uno, &e), 0);
        assert_eq!(bytes_descargados(&r, uno), 600_000);

        let comun = r.modelos().join("compartidos").join("vae.bin");
        borrar_modelo(&r, &c, "uno", &[]).unwrap();
        assert!(comun.exists() && !r.modelos().join("uno").exists());
        borrar_modelo(&r, &c, "dos", &[]).unwrap();
        assert!(!comun.exists());
    }
}
