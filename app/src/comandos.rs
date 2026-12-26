//! Comandos finos: cada uno llama al núcleo. Los errores son textos listos
//! para mostrar.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tauri::State;
use tauri_plugin_opener::OpenerExt;
use weddell_nucleo::ajustes::Ajustes;
use weddell_nucleo::archivos::{self as creaciones, ArchivoUsuario};
use weddell_nucleo::catalogo::{Apartado, Catalogo, Modelo};
use weddell_nucleo::descargas::{self, Descargador};
use weddell_nucleo::equipo::{self, Equipo};
use weddell_nucleo::historial;
use weddell_nucleo::novedades::{self, Novedad};
use weddell_nucleo::propias::{self, Hf, Propuesta, RepoHf};
use weddell_nucleo::proyectos::{self as largos, CambioParrafo, Proyecto};
use weddell_nucleo::recomendador::{self, Evaluacion};
use weddell_nucleo::rutas::Rutas;
use weddell_nucleo::tareas::muestra::{self, PeticionMuestra};
use weddell_nucleo::tareas::{
    clonar, doblar, imagen, pocket, proyecto, transcribir as texto, video, voz, Entorno,
};
use weddell_nucleo::trabajos::{Contexto, ResultadoTrabajo, TipoTrabajo, Trabajo, Trabajos};

type Respuesta<T> = Result<T, String>;

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub struct Estado {
    pub rutas: Rutas,
    pub trabajos: Trabajos,
    catalogo: Catalogo,
    equipo: Equipo,
    voz: voz::MotorVoz,
    ajustes: Mutex<Ajustes>,
    /// La versión nueva ya descargada, a falta de instalarla.
    actualizacion: Arc<Mutex<Option<novedades::Bajado>>>,
}

impl Estado {
    pub fn nuevo() -> Result<Estado, weddell_nucleo::Error> {
        let rutas = Rutas::del_sistema();
        rutas.crear()?;
        // Restos de un cierre a medias.
        let _ = std::fs::remove_dir_all(rutas.base().join("temporal"));
        let _ = std::fs::remove_dir_all(novedades::carpeta(&rutas));
        let runtime = tauri::async_runtime::handle().inner().clone();
        Ok(Estado {
            equipo: equipo::detectar(rutas.base()),
            catalogo: Catalogo::incluido()?,
            trabajos: Trabajos::nuevo_en(runtime),
            voz: voz::MotorVoz::propio(),
            ajustes: Mutex::new(Ajustes::cargar(&rutas.ajustes())),
            actualizacion: Arc::default(),
            rutas,
        })
    }

    pub fn cerrar(&self) {
        self.trabajos.cancelar_todos();
        self.voz.cerrar();
    }

    fn ajustes(&self) -> MutexGuard<'_, Ajustes> {
        self.ajustes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn equipo(&self) -> Equipo {
        let mut e = self.equipo.clone();
        e.disco_libre_gb = equipo::disco_libre(self.rutas.base())
            .map_or(-1.0, |b| (b as f32) / (1u64 << 30) as f32);
        e
    }

    /// El catálogo con las IA que añadió la persona.
    fn catalogo(&self) -> Catalogo {
        self.catalogo
            .clone()
            .con_propios(propias::cargar(&self.rutas))
    }

    fn entorno(&self) -> Entorno {
        let (elegidos, token) = {
            let a = self.ajustes();
            (a.elegidos.clone(), a.token_hf.clone())
        };
        Entorno {
            rutas: self.rutas.clone(),
            catalogo: self.catalogo(),
            equipo: self.equipo(),
            elegidos,
            voz: self.voz.clone(),
            nube: weddell_nucleo::nube::Nube::nueva(&token),
        }
    }
}

// ---------- equipo y biblioteca ----------

#[tauri::command]
pub fn equipo(estado: State<'_, Estado>) -> Equipo {
    estado.equipo()
}

#[derive(Serialize)]
pub struct ModeloVista {
    #[serde(flatten)]
    modelo: Modelo,
    evaluacion: Evaluacion,
    bytes_total: u64,
    bytes_descargados: u64,
    instalado: bool,
    descargando: bool,
    recomendado: bool,
    elegido: bool,
}

#[tauri::command(async)]
pub fn biblioteca(estado: State<'_, Estado>) -> Vec<ModeloVista> {
    let env = estado.entorno();
    let (rutas, catalogo, equipo) = (&env.rutas, &env.catalogo, &env.equipo);
    let modelos: Vec<Modelo> = catalogo
        .modelos
        .iter()
        .filter(|m| !m.oculto)
        .map(|m| recomendador::para_este_sistema(catalogo, m, equipo))
        .collect();
    let falta = |m: &Modelo| descargas::falta_para(rutas, catalogo, m, equipo);
    let apartados: std::collections::BTreeMap<Apartado, Option<String>> = Apartado::TODOS
        .into_iter()
        .map(|a| {
            let r = recomendador::recomendar_con(a, &modelos, equipo, falta);
            (a, r)
        })
        .collect();
    modelos
        .into_iter()
        .map(|m| {
            let (total_motor, hay_motor) =
                descargas::bytes_de_motores(rutas, catalogo, &m, equipo);
            ModeloVista {
                evaluacion: recomendador::evaluar_con(&m, equipo, falta(&m)),
                bytes_total: m.bytes_total() + total_motor,
                bytes_descargados: descargas::bytes_descargados(rutas, &m) + hay_motor,
                instalado: descargas::listo_para_usar(rutas, catalogo, &m, equipo),
                descargando: estado.trabajos.descarga_de(&m.id).is_some(),
                recomendado: apartados.get(&m.apartado).and_then(Option::as_ref) == Some(&m.id),
                elegido: env.elegidos.get(&m.apartado) == Some(&m.id),
                modelo: m,
            }
        })
        .collect()
}

#[tauri::command]
pub fn descargar(estado: State<'_, Estado>, id: String) -> Respuesta<String> {
    if let Some(ya) = estado.trabajos.descarga_de(&id) {
        return Ok(ya);
    }
    let env = estado.entorno();
    let nombre = env
        .catalogo
        .modelo(&id)
        .filter(|m| !m.oculto)
        .map(|m| m.nombre.clone())
        .ok_or("Esa IA ya no está en la biblioteca.")?;
    let token = estado.ajustes().token_hf.clone();
    let descargador = Descargador::nuevo(&token).map_err(error)?;
    let modelo_id = id.clone();
    Ok(estado.trabajos.encolar(
        TipoTrabajo::Descarga,
        format!("Descargando {nombre}"),
        Some(id),
        move |ctx| async move {
            descargador
                .modelo(&env.rutas, &env.catalogo, &modelo_id, &env.equipo, &ctx)
                .await?;
            Ok(ResultadoTrabajo::default())
        },
    ))
}

#[tauri::command]
pub fn pausar_descarga(estado: State<'_, Estado>, id: String) {
    if let Some(trabajo) = estado.trabajos.descarga_de(&id) {
        estado.trabajos.pausar(&trabajo);
    }
}

#[tauri::command(async)]
pub fn borrar_modelo(estado: State<'_, Estado>, id: String) -> Respuesta<()> {
    let descargando: Vec<String> = estado
        .trabajos
        .listar()
        .into_iter()
        .filter(|t| t.tipo == TipoTrabajo::Descarga && !t.estado.terminado())
        .filter_map(|t| t.modelo_id)
        .collect();
    // El motor de voz tiene el modelo abierto.
    estado.voz.cerrar();
    descargas::borrar_modelo(&estado.rutas, &estado.catalogo(), &id, &descargando).map_err(error)
}

#[tauri::command]
pub fn elegir_modelo(estado: State<'_, Estado>, apartado: Apartado, id: String) -> Respuesta<()> {
    if !estado
        .catalogo()
        .modelo(&id)
        .is_some_and(|m| m.apartado == apartado && !m.oculto)
    {
        return Err("Esa IA no es de este apartado.".into());
    }
    let mut ajustes = estado.ajustes();
    ajustes.elegidos.insert(apartado, id);
    ajustes.guardar(&estado.rutas.ajustes()).map_err(error)
}

#[tauri::command]
pub async fn inspeccionar_hf(estado: State<'_, Estado>, enlace: String) -> Respuesta<RepoHf> {
    let token = estado.ajustes().token_hf.clone();
    propias::inspeccionar_hf(&enlace, &token).await.map_err(error)
}

#[tauri::command]
pub async fn anadir_modelo(estado: State<'_, Estado>, propuesta: Propuesta) -> Respuesta<String> {
    let token = estado.ajustes().token_hf.clone();
    let hf = Hf::nuevo(&token).map_err(error)?;
    let catalogo = estado.catalogo();
    propias::anadir(&estado.rutas, &catalogo, &hf, propuesta)
        .await
        .map(|m| m.id)
        .map_err(error)
}

#[tauri::command(async)]
pub fn quitar_propio(estado: State<'_, Estado>, id: String) -> Respuesta<()> {
    propias::quitar(&estado.rutas, &estado.catalogo, &id).map_err(error)
}

// ---------- trabajos de IA ----------

fn titulo(prefijo: &str, detalle: &str) -> String {
    let corto: String = detalle.trim().chars().take(40).collect();
    let mas = if detalle.trim().chars().count() > 40 {
        "…"
    } else {
        ""
    };
    format!("{prefijo}: {corto}{mas}")
}

fn nombre_de(ruta: &Path) -> String {
    ruta.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn encolar<F, Fut>(
    estado: &Estado,
    tipo: TipoTrabajo,
    titulo: String,
    modelo_id: Option<String>,
    hacer: F,
) -> String
where
    F: FnOnce(Entorno, Contexto) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<ResultadoTrabajo, weddell_nucleo::Error>>
        + Send
        + 'static,
{
    let env = estado.entorno();
    estado
        .trabajos
        .encolar(tipo, titulo, modelo_id, move |ctx| hacer(env, ctx))
}

#[tauri::command]
pub fn hablar(estado: State<'_, Estado>, peticion: voz::Peticion) -> Respuesta<String> {
    voz::revisar_texto(&peticion.texto).map_err(error)?;
    let elegida = peticion.voz.as_deref().unwrap_or_default();
    let clonada = largos::es_clonada(elegida);
    let tipo = if clonada {
        TipoTrabajo::Clonar
    } else {
        TipoTrabajo::Voz
    };
    let nombre = titulo("Voz", &peticion.texto);
    // En las voces de Pocket el modelo pedido no cuenta.
    let pocket = elegida.starts_with(pocket::PREFIJO_ID);
    let modelo = peticion.modelo_id.clone().filter(|_| !pocket);
    Ok(encolar(&estado, tipo, nombre, modelo, move |env, ctx| {
        voz::hablar(env, peticion, ctx)
    }))
}

#[tauri::command]
pub fn transcribir(estado: State<'_, Estado>, peticion: texto::Peticion) -> String {
    let nombre = titulo("Transcribir", &nombre_de(&peticion.archivo));
    let modelo = peticion.modelo_id.clone();
    encolar(&estado, TipoTrabajo::Transcribir, nombre, modelo, move |env, ctx| {
        texto::transcribir(env, peticion, ctx)
    })
}

#[tauri::command(async)]
pub fn corregir_transcripcion(
    estado: State<'_, Estado>,
    ruta: PathBuf,
    segmentos: Vec<texto::Segmento>,
) -> Respuesta<texto::Corregida> {
    texto::corregir(&estado.rutas, &ruta, segmentos).map_err(error)
}

#[tauri::command]
pub fn doblar(estado: State<'_, Estado>, peticion: doblar::Peticion) -> String {
    let nombre = titulo("Doblar", &nombre_de(&peticion.video));
    encolar(&estado, TipoTrabajo::Doblar, nombre, None, move |env, ctx| {
        doblar::doblar(env, peticion, ctx)
    })
}

#[tauri::command]
pub fn crear_imagen(estado: State<'_, Estado>, peticion: imagen::Peticion) -> String {
    let nombre = titulo("Imagen", &peticion.texto);
    let modelo = peticion.modelo_id.clone();
    encolar(&estado, TipoTrabajo::Imagen, nombre, modelo, move |env, ctx| {
        imagen::crear(env, peticion, ctx)
    })
}

#[tauri::command]
pub fn crear_video(estado: State<'_, Estado>, peticion: video::Peticion) -> String {
    let nombre = titulo("Video", &peticion.texto);
    let modelo = peticion.modelo_id.clone();
    encolar(&estado, TipoTrabajo::Video, nombre, modelo, move |env, ctx| {
        video::crear(env, peticion, ctx)
    })
}

#[tauri::command]
pub fn trabajos(estado: State<'_, Estado>) -> Vec<Trabajo> {
    estado.trabajos.listar()
}

#[tauri::command]
pub fn cancelar(estado: State<'_, Estado>, id: String) {
    estado.trabajos.cancelar(&id);
}

// ---------- voces ----------

#[tauri::command]
pub fn voces(estado: State<'_, Estado>) -> Vec<clonar::Voz> {
    clonar::voces(&estado.entorno())
}

#[tauri::command]
pub async fn guardar_voz(
    estado: State<'_, Estado>,
    peticion: clonar::PeticionVoz,
) -> Respuesta<String> {
    let env = estado.entorno();
    clonar::guardar_voz(&env, peticion, &Contexto::suelto())
        .await
        .map_err(error)
}

#[tauri::command]
pub fn borrar_voz(estado: State<'_, Estado>, id: String) -> Respuesta<()> {
    clonar::borrar_voz(&estado.rutas, &id).map_err(error)
}

#[tauri::command]
pub async fn muestra_voz(
    estado: State<'_, Estado>,
    peticion: PeticionMuestra,
) -> Respuesta<PathBuf> {
    let env = estado.entorno();
    muestra::muestra(&env, peticion).await.map_err(error)
}

// ---------- proyectos ----------

#[tauri::command(async)]
pub fn proyectos(estado: State<'_, Estado>) -> Respuesta<Vec<largos::Resumen>> {
    largos::listar(&estado.rutas).map_err(error)
}

#[tauri::command(async)]
pub fn crear_proyecto(
    estado: State<'_, Estado>,
    nombre: String,
    idioma: String,
    voz: String,
    velocidad: Option<f32>,
    texto: String,
) -> Respuesta<Proyecto> {
    let nuevo = largos::Nuevo {
        nombre,
        idioma,
        voz,
        velocidad,
        texto,
    };
    largos::crear(&estado.rutas, nuevo).map_err(error)
}

#[tauri::command(async)]
pub fn abrir_proyecto(estado: State<'_, Estado>, id: String) -> Respuesta<Proyecto> {
    largos::abrir(&estado.rutas, &id).map_err(error)
}

#[tauri::command(async)]
pub fn guardar_proyecto(
    estado: State<'_, Estado>,
    id: String,
    nombre: String,
    idioma: String,
    pausa: f64,
    parrafos: Vec<CambioParrafo>,
) -> Respuesta<Proyecto> {
    let cambios = largos::Cambios {
        id,
        nombre,
        idioma,
        pausa,
        parrafos,
    };
    largos::guardar(&estado.rutas, cambios).map_err(error)
}

#[tauri::command(async)]
pub fn borrar_proyecto(estado: State<'_, Estado>, id: String) -> Respuesta<()> {
    largos::borrar(&estado.rutas, &id).map_err(error)
}

#[tauri::command(async)]
pub fn leer_texto(ruta: PathBuf) -> Respuesta<largos::TextoLeido> {
    largos::leer_texto(&ruta).map_err(error)
}

/// Reserva el proyecto y devuelve su nombre, que es el título del trabajo.
fn reservar(estado: &Estado, id: &str) -> Respuesta<(largos::Ocupado, String)> {
    let ocupado = largos::ocupar(&estado.rutas, id).map_err(error)?;
    let nombre = largos::leer(&estado.rutas, id).map_err(error)?.nombre;
    Ok((ocupado, nombre))
}

#[tauri::command(async)]
pub fn generar_proyecto(
    estado: State<'_, Estado>,
    id: String,
    parrafos: Option<Vec<String>>,
) -> Respuesta<String> {
    let (ocupado, nombre) = reservar(&estado, &id)?;
    Ok(encolar(&estado, TipoTrabajo::Proyecto, nombre, None, move |env, ctx| {
        proyecto::generar(env, ocupado, parrafos, ctx)
    }))
}

#[tauri::command(async)]
pub fn exportar_proyecto(
    estado: State<'_, Estado>,
    id: String,
    formato: String,
) -> Respuesta<String> {
    let (ocupado, nombre) = reservar(&estado, &id)?;
    Ok(encolar(&estado, TipoTrabajo::Proyecto, nombre, None, move |env, ctx| {
        proyecto::exportar(env, ocupado, formato, ctx)
    }))
}

// ---------- historial y MP3 ----------

#[tauri::command(async)]
pub fn historial_voz(estado: State<'_, Estado>) -> Respuesta<Vec<historial::Audio>> {
    historial::listar(&estado.rutas).map_err(error)
}

#[derive(Serialize)]
pub struct Mp3 {
    listo: bool,
    bytes: u64,
}

#[tauri::command(async)]
pub fn mp3_disponible(estado: State<'_, Estado>) -> Mp3 {
    let env = estado.entorno();
    Mp3 {
        listo: env.ffmpeg().is_ok(),
        bytes: descargas::falta_ffmpeg(&env.rutas, &env.catalogo, &env.equipo),
    }
}

const TITULO_FFMPEG: &str = "Descargando FFmpeg para MP3";

#[tauri::command]
pub fn descargar_mp3(estado: State<'_, Estado>) -> Respuesta<String> {
    let en_marcha = estado.trabajos.listar().into_iter().find(|t| {
        t.tipo == TipoTrabajo::Descarga && !t.estado.terminado() && t.titulo == TITULO_FFMPEG
    });
    if let Some(ya) = en_marcha {
        return Ok(ya.id);
    }
    let token = estado.ajustes().token_hf.clone();
    let descargador = Descargador::nuevo(&token).map_err(error)?;
    let tipo = TipoTrabajo::Descarga;
    Ok(encolar(&estado, tipo, TITULO_FFMPEG.into(), None, move |env, ctx| async move {
        descargador
            .ffmpeg(&env.rutas, &env.catalogo, &env.equipo, &ctx)
            .await?;
        Ok(ResultadoTrabajo::default())
    }))
}

#[tauri::command]
pub async fn guardar_mp3(estado: State<'_, Estado>, ruta: PathBuf) -> Respuesta<PathBuf> {
    let env = estado.entorno();
    historial::guardar_mp3(&env, &ruta, &Contexto::suelto())
        .await
        .map_err(error)
}

// ---------- archivos ----------

#[tauri::command(async)]
pub fn archivos(estado: State<'_, Estado>) -> Respuesta<Vec<ArchivoUsuario>> {
    creaciones::listar(&estado.rutas).map_err(error)
}

#[tauri::command(async)]
pub fn abrir_archivo(
    app: tauri::AppHandle,
    estado: State<'_, Estado>,
    ruta: PathBuf,
) -> Respuesta<()> {
    let ruta = creaciones::dentro_de_salidas(&estado.rutas, &ruta).map_err(error)?;
    app.opener()
        .open_path(sin_prefijo(&ruta), None::<&str>)
        .map_err(|_| "No se pudo abrir el archivo.".to_string())
}

#[tauri::command(async)]
pub fn mostrar_en_carpeta(
    app: tauri::AppHandle,
    estado: State<'_, Estado>,
    ruta: PathBuf,
) -> Respuesta<()> {
    let ruta = creaciones::dentro_de_salidas(&estado.rutas, &ruta).map_err(error)?;
    app.opener()
        .reveal_item_in_dir(sin_prefijo(&ruta))
        .map_err(|_| "No se pudo abrir la carpeta.".to_string())
}

/// El Explorador no entiende el prefijo `\\?\` de las rutas canónicas.
fn sin_prefijo(ruta: &Path) -> String {
    let t = ruta.to_string_lossy();
    t.strip_prefix(r"\\?\").unwrap_or(&t).to_string()
}

#[tauri::command(async)]
pub fn borrar_archivo(estado: State<'_, Estado>, ruta: PathBuf) -> Respuesta<()> {
    creaciones::borrar(&estado.rutas, &ruta).map_err(error)
}

/// Solo https y sitios conocidos.
fn enlace_permitido(url: &str) -> bool {
    let Some(resto) = url.strip_prefix("https://") else {
        return false;
    };
    let anfitrion = resto.split(['/', '?', '#']).next().unwrap_or_default();
    ["huggingface.co", "github.com", "weddell.lat", "www.weddell.lat"].contains(&anfitrion)
}

#[tauri::command]
pub fn abrir_enlace(app: tauri::AppHandle, url: String) -> Respuesta<()> {
    if !enlace_permitido(&url) || url.chars().any(|c| c.is_whitespace() || c == '\\') {
        return Err("Por seguridad no se abre ese enlace.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "No se pudo abrir el navegador.".to_string())
}

// ---------- ajustes ----------

#[tauri::command]
pub fn ajustes(estado: State<'_, Estado>) -> Ajustes {
    let mut ajustes = estado.ajustes().clone();
    if !ajustes.voces_favoritas.is_empty() {
        clonar::quitar_perdidas(&estado.entorno(), &mut ajustes.voces_favoritas);
    }
    ajustes
}

#[tauri::command]
pub fn guardar_ajustes(estado: State<'_, Estado>, ajustes: Ajustes) -> Respuesta<()> {
    let mut actuales = estado.ajustes();
    // Lo elegido solo cambia con `elegir_modelo`: la interfaz puede traerlo viejo.
    let elegidos = std::mem::take(&mut actuales.elegidos);
    *actuales = Ajustes { elegidos, ..ajustes };
    actuales.guardar(&estado.rutas.ajustes()).map_err(error)
}

#[tauri::command]
pub async fn buscar_version(app: tauri::AppHandle) -> Respuesta<Option<Novedad>> {
    novedades::buscar(&app.package_info().version.to_string())
        .await
        .map_err(error)
}

/// Baja el instalador de la versión nueva. Vuelve a preguntar a GitHub: de la
/// interfaz no se acepta ninguna dirección.
#[tauri::command]
pub async fn descargar_actualizacion(
    app: tauri::AppHandle,
    estado: State<'_, Estado>,
) -> Respuesta<String> {
    let nueva = novedades::buscar(&app.package_info().version.to_string())
        .await
        .map_err(error)?
        .ok_or("Ya tienes la versión más reciente.")?;
    let titulo = format!("Descargando Weddell Rustudio {}", nueva.version);
    let en_marcha = estado
        .trabajos
        .listar()
        .into_iter()
        .find(|t| !t.estado.terminado() && t.titulo == titulo);
    if let Some(ya) = en_marcha {
        return Ok(ya.id);
    }
    let guardar = estado.actualizacion.clone();
    Ok(encolar(&estado, TipoTrabajo::Descarga, titulo, None, move |env, ctx| async move {
        let bajado = nueva.bajar(&env.rutas, &ctx).await?;
        *guardar.lock().unwrap_or_else(PoisonError::into_inner) = Some(bajado);
        Ok(ResultadoTrabajo::default())
    }))
}

/// Abre el instalador ya descargado y cierra la app, que se vuelve a abrir sola.
#[tauri::command(async)]
pub fn instalar_actualizacion(app: tauri::AppHandle, estado: State<'_, Estado>) -> Respuesta<()> {
    let bajado = estado
        .actualizacion
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .ok_or("Primero hay que descargar la versión nueva.")?;
    bajado.abrir().map_err(error)?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn carpeta_datos(estado: State<'_, Estado>) -> String {
    estado.rutas.base().to_string_lossy().into_owned()
}

#[tauri::command(async)]
pub fn abrir_carpeta_datos(app: tauri::AppHandle, estado: State<'_, Estado>) -> Respuesta<()> {
    app.opener()
        .open_path(sin_prefijo(estado.rutas.base()), None::<&str>)
        .map_err(|_| "No se pudo abrir la carpeta.".to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_enlaces_conocidos() {
        assert!(enlace_permitido("https://huggingface.co/settings/tokens"));
        assert!(enlace_permitido("https://weddell.lat"));
        for mal in [
            "http://github.com/a",
            "https://github.com.ejemplo.com/a",
            "https://huggingface.co@ejemplo.com/",
            "file:///c:/windows",
        ] {
            assert!(!enlace_permitido(mal), "{mal}");
        }
    }
}
