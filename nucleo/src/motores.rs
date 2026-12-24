//! Ejecutar los motores: sin consola, sin dejar procesos vivos y con la salida
//! leída línea a línea.

use std::ffi::OsStr;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, UNIX_EPOCH};

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;

use crate::catalogo::{variantes_necesarias, Aceleracion, Catalogo};
use crate::descargas::ejecutable;
use crate::equipo::Equipo;
use crate::rutas::Rutas;
use crate::trabajos::Contexto;
use crate::{Error, Resultado};

/// Un programa en el `PATH`.
pub fn en_el_path(nombre: &str) -> Option<PathBuf> {
    let nombre = format!("{nombre}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|c| c.join(&nombre))
        .find(|r| r.is_file())
}

pub fn ffmpeg_del_sistema() -> Option<PathBuf> {
    static RUTA: OnceLock<Option<PathBuf>> = OnceLock::new();
    RUTA.get_or_init(|| en_el_path("ffmpeg")).clone()
}

/// El ffmpeg del sistema o, si no hay, el que bajó la app.
pub fn ffmpeg(rutas: &Rutas, catalogo: &Catalogo, equipo: &Equipo) -> Resultado<PathBuf> {
    ffmpeg_del_sistema()
        .or_else(|| {
            instalados(rutas, catalogo, "ffmpeg", equipo)
                .into_iter()
                .next()
                .map(|m| m.programa)
        })
        .ok_or_else(|| {
            Error::nuevo(
                "Falta la herramienta de audio y video (FFmpeg). Se descarga junto con las IA de Transcribir y de Crear video.",
            )
        })
}

#[derive(Debug, Clone)]
pub struct Instalado {
    pub aceleracion: Aceleracion,
    pub programa: PathBuf,
}

/// Las variantes instaladas de un motor, la de la tarjeta primero y la de
/// procesador como respaldo. Sin Vulkan en el sistema, esa variante no cuenta.
pub fn instalados(
    rutas: &Rutas,
    catalogo: &Catalogo,
    motor_id: &str,
    equipo: &Equipo,
) -> Vec<Instalado> {
    let Some(motor) = catalogo.motor(motor_id) else {
        return Vec::new();
    };
    variantes_necesarias(motor, equipo)
        .into_iter()
        .filter(|v| !(equipo.sin_vulkan && v.aceleracion == Aceleracion::Vulkan))
        .filter_map(|v| {
            Some(Instalado {
                aceleracion: v.aceleracion,
                programa: ejecutable(rutas, motor, v)?,
            })
        })
        .collect()
}

/// En macOS solo hay programa para Metal. Los que saben apagar la tarjeta se
/// reintentan con el procesador usando ese mismo programa.
pub fn con_procesador(mut motores: Vec<Instalado>) -> Vec<Instalado> {
    if let [solo] = motores.as_slice() {
        if solo.aceleracion == Aceleracion::Metal {
            let programa = solo.programa.clone();
            motores.push(Instalado {
                aceleracion: Aceleracion::Cpu,
                programa,
            });
        }
    }
    motores
}

/// Los avisos con los que empieza un trabajo que podría usar la tarjeta.
pub fn avisos_iniciales(equipo: &Equipo) -> Vec<String> {
    if equipo.sin_vulkan && equipo.principal().is_some() {
        vec!["No se encontró Vulkan (libvulkan1): la tarjeta gráfica puede quedar sin usar y todo irá más lento. Instálalo con el gestor de paquetes de tu sistema.".to_string()]
    } else {
        Vec::new()
    }
}

pub fn comando(programa: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(programa);
    c.stdin(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    // Grupo propio: al cerrar se mata con todo lo que haya lanzado.
    #[cfg(unix)]
    c.process_group(0);
    #[cfg(target_os = "linux")]
    // SAFETY: `prctl` se puede llamar entre `fork` y `exec`.
    unsafe {
        // Si la app muere como sea, el núcleo mata al motor.
        c.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong);
            Ok(())
        });
    }
    c
}

/// Grupos de procesos de los motores abiertos.
#[cfg(unix)]
static GRUPOS: std::sync::Mutex<Vec<i32>> = std::sync::Mutex::new(Vec::new());

#[cfg(unix)]
fn matar_grupo(grupo: i32) {
    // SAFETY: solo envía una señal; si el grupo ya no existe, no hace nada.
    unsafe {
        libc::kill(-grupo, libc::SIGKILL);
    }
}

/// Cierra los motores que sigan abiertos. La app lo llama al salir; en Windows
/// no hace falta, de eso se encarga el Job Object.
pub fn cerrar_motores() {
    #[cfg(unix)]
    for grupo in GRUPOS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .drain(..)
    {
        matar_grupo(grupo);
    }
}

/// Mientras exista, el motor está anotado; al soltarlo se cierra su grupo.
pub struct Vigilado {
    #[cfg(unix)]
    grupo: Option<i32>,
}

#[cfg(unix)]
impl Drop for Vigilado {
    fn drop(&mut self) {
        let Some(grupo) = self.grupo else { return };
        let mut grupos = GRUPOS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = grupos.iter().position(|&g| g == grupo) {
            grupos.swap_remove(i);
            matar_grupo(grupo);
        }
    }
}

/// En Windows, mete el proceso en un Job Object: si la app muere como sea, el
/// sistema cierra también sus motores. En Unix, anota su grupo.
pub fn vigilar(hijo: &Child) -> Vigilado {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        static TRABAJO: OnceLock<usize> = OnceLock::new();
        let trabajo = *TRABAJO.get_or_init(|| {
            // SAFETY: el identificador se guarda abierto mientras viva la app.
            unsafe {
                let Ok(t) = CreateJobObjectW(None, None) else {
                    return 0;
                };
                let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let _ = SetInformationJobObject(
                    t,
                    JobObjectExtendedLimitInformation,
                    std::ptr::from_ref(&limites).cast(),
                    std::mem::size_of_val(&limites) as u32,
                );
                t.0 as usize
            }
        });
        if let (true, Some(proceso)) = (trabajo != 0, hijo.raw_handle()) {
            // SAFETY: ambos identificadores son válidos en este momento.
            unsafe {
                let _ = AssignProcessToJobObject(HANDLE(trabajo as *mut _), HANDLE(proceso.cast()));
            }
        }
    }
    #[cfg(unix)]
    {
        let grupo = hijo.id().and_then(|id| i32::try_from(id).ok());
        if let Some(g) = grupo {
            GRUPOS
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(g);
        }
        Vigilado { grupo }
    }
    #[cfg(not(unix))]
    {
        let _ = hijo;
        Vigilado {}
    }
}

/// Anota en `registro.txt` (se reinicia al pasar de 2 MB).
pub fn registrar(rutas: &Rutas, texto: &str) {
    let ruta = rutas.registro();
    if std::fs::metadata(&ruta).is_ok_and(|m| m.len() > 2 << 20) {
        let _ = std::fs::remove_file(&ruta);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ruta)
    {
        let segundos = UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
        let _ = writeln!(f, "[{segundos}] {texto}");
    }
}

/// Reparte por líneas, cortando en `\n` o en `\r` (barras de progreso).
fn leer_lineas(mut desde: impl AsyncRead + Unpin + Send + 'static, a: mpsc::UnboundedSender<String>) {
    tokio::spawn(async move {
        let mut pendiente = Vec::new();
        let mut trozo = [0; 4096];
        loop {
            let n = desde.read(&mut trozo).await.unwrap_or(0);
            for &b in &trozo[..n] {
                if b != b'\n' && b != b'\r' {
                    pendiente.push(b);
                } else if !pendiente.is_empty() {
                    let _ = a.send(String::from_utf8_lossy(&pendiente).into_owned());
                    pendiente.clear();
                }
            }
            if n == 0 {
                if !pendiente.is_empty() {
                    let _ = a.send(String::from_utf8_lossy(&pendiente).into_owned());
                }
                break;
            }
        }
    });
}

/// Ejecuta un motor hasta que termina, pasando cada línea de su salida.
/// Cancelar lo mata. Si falla, el final de la salida queda en el registro.
pub async fn ejecutar(
    mut comando: Command,
    nombre: &str,
    rutas: &Rutas,
    ctx: &Contexto,
    linea: &mut (dyn FnMut(&str) + Send),
) -> Resultado<()> {
    comando.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut hijo = comando.spawn().map_err(|e| {
        registrar(rutas, &format!("{nombre} no arrancó: {e}"));
        Error::nuevo(format!("No se pudo arrancar {nombre}."))
    })?;
    let _vigilado = vigilar(&hijo);
    let (envio, mut recibo) = mpsc::unbounded_channel();
    if let Some(s) = hijo.stdout.take() {
        leer_lineas(s, envio.clone());
    }
    if let Some(s) = hijo.stderr.take() {
        leer_lineas(s, envio.clone());
    }
    drop(envio);
    let mut cola = std::collections::VecDeque::with_capacity(41);
    loop {
        tokio::select! {
            _ = ctx.al_cancelar() => {
                let _ = hijo.kill().await;
                return Err(Error::Cancelado);
            }
            l = recibo.recv() => {
                let Some(l) = l else { break };
                linea(&l);
                cola.push_back(l);
                if cola.len() > 40 {
                    cola.pop_front();
                }
            }
        }
    }
    let estado = tokio::select! {
        _ = ctx.al_cancelar() => {
            let _ = hijo.kill().await;
            return Err(Error::Cancelado);
        }
        e = hijo.wait() => e?,
    };
    if estado.success() {
        return Ok(());
    }
    let cola: Vec<String> = cola.into();
    registrar(rutas, &format!("{nombre} terminó con {estado}:\n{}", cola.join("\n")));
    Err(Error::nuevo(format!(
        "{nombre} falló. El detalle quedó en el registro (registro.txt, en la carpeta de datos)."
    )))
}

/// Tras un fallo con la tarjeta, decide si se repite con la siguiente variante.
pub fn seguir_con_respaldo(
    error: Error,
    quedan: bool,
    avisos: &mut Vec<String>,
    ctx: &Contexto,
) -> Resultado<()> {
    if error == Error::Cancelado || !quedan {
        return Err(error);
    }
    let aviso = "La tarjeta gráfica falló; se usó el procesador, que es más lento. Actualizar el controlador de video puede arreglarlo.";
    ctx.progreso(None, "La tarjeta gráfica falló. Probando con el procesador…");
    avisos.push(aviso.to_string());
    Ok(())
}

/// Carpeta de trabajo temporal dentro de los datos; se borra al soltarla.
pub struct Temporal(PathBuf);

impl Temporal {
    pub fn nueva(rutas: &Rutas) -> Resultado<Temporal> {
        static N: AtomicU64 = AtomicU64::new(0);
        let ahora = UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis());
        let ruta = rutas.base().join("temporal").join(format!(
            "{ahora}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&ruta)?;
        Ok(Temporal(ruta))
    }

    pub fn ruta(&self) -> &Path {
        &self.0
    }
}

impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `destino` visto desde `carpeta`. Varios motores no entienden acentos en sus
/// argumentos: dentro de la carpeta de datos, la ruta relativa no tiene ninguno.
pub fn relativa(carpeta: &Path, destino: &Path) -> PathBuf {
    let a: Vec<Component> = carpeta.components().collect();
    let b: Vec<Component> = destino.components().collect();
    let comunes = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if comunes == 0 || (comunes == 1 && destino.is_absolute() && a.len() > 1 && cfg!(windows)) {
        return destino.to_path_buf();
    }
    let mut r: PathBuf = a[comunes..].iter().map(|_| "..").collect();
    r.extend(&b[comunes..]);
    r
}

pub fn puerto_libre() -> Resultado<u16> {
    Ok(std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

/// 32 cifras al azar para proteger el servidor local de un motor.
pub fn clave_aleatoria() -> String {
    use std::hash::{BuildHasher, RandomState};
    let uno = || RandomState::new().hash_one(std::process::id());
    format!("{:016x}{:016x}", uno(), uno())
}

/// Un motor que se queda escuchando en 127.0.0.1. Se cierra al soltarlo.
pub struct Servidor {
    hijo: Child,
    _vigilado: Vigilado,
    pub base: String,
    pub clave: String,
    pub cliente: reqwest::Client,
}

impl Servidor {
    /// Arranca y espera a que `/health` responda.
    pub async fn arrancar(
        mut comando: Command,
        puerto: u16,
        clave: String,
        nombre: &str,
        rutas: &Rutas,
        ctx: &Contexto,
    ) -> Resultado<Servidor> {
        let registro = rutas.base().join("motor.log");
        let salida = std::fs::File::create(&registro)?;
        comando
            .stdout(salida.try_clone()?)
            .stderr(salida);
        let mut hijo = comando.spawn().map_err(|e| {
            registrar(rutas, &format!("{nombre} no arrancó: {e}"));
            Error::nuevo(format!("No se pudo arrancar {nombre}."))
        })?;
        let vigilado = vigilar(&hijo);
        let cliente = reqwest::Client::builder().no_proxy().build()?;
        let base = format!("http://127.0.0.1:{puerto}");
        let limite = tokio::time::Instant::now() + Duration::from_secs(600);
        loop {
            if ctx.cancelado() {
                return Err(Error::Cancelado);
            }
            let vivo = hijo.try_wait()?.is_none();
            if vivo
                && cliente
                    .get(format!("{base}/health"))
                    .timeout(Duration::from_secs(2))
                    .send()
                    .await
                    .is_ok_and(|r| r.status().is_success())
            {
                break;
            }
            if !vivo || tokio::time::Instant::now() > limite {
                let texto = std::fs::read(&registro).unwrap_or_default();
                let cola = &texto[texto.len().saturating_sub(4000)..];
                registrar(rutas, &format!("{nombre} no arrancó:\n{}", String::from_utf8_lossy(cola)));
                return Err(Error::nuevo(format!(
                    "{nombre} no pudo cargar la IA. El detalle quedó en el registro."
                )));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        Ok(Servidor {
            hijo,
            _vigilado: vigilado,
            base,
            clave,
            cliente,
        })
    }

    pub async fn cerrar(mut self) {
        let _ = self.hijo.kill().await;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rutas_relativas_sin_acentos() {
        let base = Path::new("/home/José/datos");
        let desde = base.join("temporal").join("1");
        let hacia = base.join("modelos").join("m.bin");
        assert_eq!(relativa(&desde, &hacia), Path::new("../../modelos/m.bin"));
        assert!(relativa(&desde, &hacia).to_str().unwrap().is_ascii());
        assert_eq!(clave_aleatoria().len(), 32);
        assert_ne!(clave_aleatoria(), clave_aleatoria());
    }

    #[test]
    fn en_mac_se_reintenta_con_el_procesador() {
        let uno = |aceleracion| Instalado {
            aceleracion,
            programa: PathBuf::from("motor"),
        };
        let lista = con_procesador(vec![uno(Aceleracion::Metal)]);
        assert_eq!(lista.len(), 2);
        assert_eq!(lista[1].aceleracion, Aceleracion::Cpu);
        assert_eq!(con_procesador(vec![uno(Aceleracion::Vulkan)]).len(), 1);
    }
}
