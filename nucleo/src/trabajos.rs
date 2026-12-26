//! Cola de trabajos: la IA va de uno en uno y las descargas de dos en dos.
//!
//! Cada cambio se publica por un canal `broadcast` (máximo 10 avisos de
//! progreso por segundo y trabajo; los cambios de estado salen al momento).
//! Si un suscriptor se atrasa (`Lagged`), debe volver a pedir `listar()`.

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::runtime::Handle;
use tokio::sync::{broadcast, mpsc, OwnedSemaphorePermit, Semaphore};
use tokio_util::sync::CancellationToken;

use crate::Error;

const INTERVALO: Duration = Duration::from_millis(100);
/// Lo que se le deja a un trabajo cancelado para cerrar antes de cortarlo.
const GRACIA: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoTrabajo {
    Voz,
    Clonar,
    Transcribir,
    Doblar,
    Imagen,
    Video,
    Proyecto,
    Descarga,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoTrabajo {
    EnCola,
    EnMarcha,
    Listo,
    Error,
    Cancelado,
    Pausado,
}

impl EstadoTrabajo {
    pub fn terminado(self) -> bool {
        !matches!(self, EstadoTrabajo::EnCola | EstadoTrabajo::EnMarcha)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResultadoTrabajo {
    pub archivos: Vec<PathBuf>,
    #[serde(default)]
    pub texto: Option<String>,
    #[serde(default)]
    pub datos: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trabajo {
    pub id: String,
    pub tipo: TipoTrabajo,
    pub titulo: String,
    pub estado: EstadoTrabajo,
    /// De 0 a 1; `None` si no se sabe.
    pub progreso: Option<f32>,
    pub mensaje: String,
    pub resultado: Option<ResultadoTrabajo>,
    pub error: Option<String>,
    pub modelo_id: Option<String>,
}

struct Ficha {
    trabajo: Trabajo,
    cancelar: CancellationToken,
    pausar: bool,
    ultimo_aviso: Instant,
    aviso_programado: bool,
    /// Lo que falta por hacer; `None` en cuanto empieza o se detiene.
    hacer: Option<Hacer>,
}

#[derive(Default)]
struct Mapa {
    fichas: HashMap<String, Ficha>,
    orden: Vec<String>,
}

struct Publicador {
    mapa: Mutex<Mapa>,
    avisos: broadcast::Sender<Trabajo>,
    runtime: Handle,
}

impl Publicador {
    fn mapa(&self) -> MutexGuard<'_, Mapa> {
        self.mapa.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Se envía siempre con el mapa bloqueado, para que nada llegue desordenado.
    fn avisar(&self, ficha: &mut Ficha) {
        ficha.ultimo_aviso = Instant::now();
        let _ = self.avisos.send(ficha.trabajo.clone());
    }

    fn progreso(self: &Arc<Self>, id: &str, progreso: Option<f32>, mensaje: String) {
        let mut mapa = self.mapa();
        let Some(f) = mapa.fichas.get_mut(id) else {
            return;
        };
        if f.trabajo.estado != EstadoTrabajo::EnMarcha {
            return;
        }
        f.trabajo.progreso = progreso.map(|p| p.clamp(0.0, 1.0));
        f.trabajo.mensaje = mensaje;
        if f.aviso_programado {
            return;
        }
        let pasado = f.ultimo_aviso.elapsed();
        if pasado >= INTERVALO {
            self.avisar(f);
            return;
        }
        // Demasiado pronto: se envía lo último que haya cuando toque.
        f.aviso_programado = true;
        let (yo, id) = (self.clone(), id.to_string());
        self.runtime.spawn(async move {
            tokio::time::sleep(INTERVALO - pasado).await;
            let mut mapa = yo.mapa();
            if let Some(f) = mapa.fichas.get_mut(&id) {
                f.aviso_programado = false;
                if f.trabajo.estado == EstadoTrabajo::EnMarcha {
                    yo.avisar(f);
                }
            }
        });
    }
}

/// Lo que recibe un trabajo en marcha.
#[derive(Clone)]
pub struct Contexto {
    destino: Option<(Arc<Publicador>, String)>,
    cancelar: CancellationToken,
}

impl Contexto {
    /// Un contexto sin cola detrás (pruebas y usos directos).
    pub fn suelto() -> Contexto {
        Contexto {
            destino: None,
            cancelar: CancellationToken::new(),
        }
    }

    pub fn progreso(&self, progreso: Option<f32>, mensaje: impl Into<String>) {
        if let Some((publicador, id)) = &self.destino {
            publicador.progreso(id, progreso, mensaje.into());
        }
    }

    pub fn cancelado(&self) -> bool {
        self.cancelar.is_cancelled()
    }

    /// Para `tokio::select!`: termina cuando se cancela.
    pub async fn al_cancelar(&self) {
        self.cancelar.cancelled().await;
    }

    pub fn token(&self) -> &CancellationToken {
        &self.cancelar
    }
}

type Tarea = Pin<Box<dyn Future<Output = Result<ResultadoTrabajo, Error>> + Send>>;
type Hacer = Box<dyn FnOnce(Contexto) -> Tarea + Send>;
type Encargo = (String, CancellationToken);

#[derive(Default)]
struct Colas {
    ia: Option<mpsc::UnboundedSender<Encargo>>,
    descargas: Option<mpsc::UnboundedSender<Encargo>>,
}

/// Gestor de trabajos. Clonarlo es barato y comparte las mismas colas.
#[derive(Clone)]
pub struct Trabajos {
    publicador: Arc<Publicador>,
    colas: Arc<Mutex<Colas>>,
    siguiente: Arc<AtomicU64>,
}

impl Trabajos {
    /// Debe llamarse dentro de un runtime de tokio (o usar [`Trabajos::nuevo_en`]).
    pub fn nuevo() -> Trabajos {
        Trabajos::nuevo_en(Handle::current())
    }

    pub fn nuevo_en(runtime: Handle) -> Trabajos {
        Trabajos {
            publicador: Arc::new(Publicador {
                mapa: Mutex::default(),
                avisos: broadcast::channel(1024).0,
                runtime,
            }),
            colas: Arc::default(),
            siguiente: Arc::default(),
        }
    }

    pub fn suscribir(&self) -> broadcast::Receiver<Trabajo> {
        self.publicador.avisos.subscribe()
    }

    /// Pone un trabajo en la cola que le toca y devuelve su id.
    pub fn encolar<F, Fut>(
        &self,
        tipo: TipoTrabajo,
        titulo: impl Into<String>,
        modelo_id: Option<String>,
        hacer: F,
    ) -> String
    where
        F: FnOnce(Contexto) -> Fut + Send + 'static,
        Fut: Future<Output = Result<ResultadoTrabajo, Error>> + Send + 'static,
    {
        let ahora = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let id = format!("t{ahora}-{}", self.siguiente.fetch_add(1, Ordering::Relaxed));
        let cancelar = CancellationToken::new();
        let hacer: Hacer = Box::new(move |ctx| Box::pin(hacer(ctx)));
        {
            let mut mapa = self.publicador.mapa();
            let mut ficha = Ficha {
                trabajo: Trabajo {
                    id: id.clone(),
                    tipo,
                    titulo: titulo.into(),
                    estado: EstadoTrabajo::EnCola,
                    progreso: None,
                    mensaje: "En cola".to_string(),
                    resultado: None,
                    error: None,
                    modelo_id,
                },
                cancelar: cancelar.clone(),
                pausar: false,
                ultimo_aviso: Instant::now(),
                aviso_programado: false,
                hacer: Some(hacer),
            };
            self.publicador.avisar(&mut ficha);
            mapa.orden.push(id.clone());
            mapa.fichas.insert(id.clone(), ficha);
        }
        let mut colas = self.colas.lock().unwrap_or_else(PoisonError::into_inner);
        let (cola, a_la_vez) = if tipo == TipoTrabajo::Descarga {
            (&mut colas.descargas, 2)
        } else {
            (&mut colas.ia, 1)
        };
        let cola = cola.get_or_insert_with(|| self.abrir_cola(a_la_vez));
        let _ = cola.send((id.clone(), cancelar));
        id
    }

    /// Reparte en orden de llegada, con `a_la_vez` huecos.
    fn abrir_cola(&self, a_la_vez: usize) -> mpsc::UnboundedSender<Encargo> {
        let (envio, mut recibo) = mpsc::unbounded_channel::<Encargo>();
        // Si se suelta el gestor, se cierra el envío y este reparto termina.
        let publicador = self.publicador.clone();
        let huecos = Arc::new(Semaphore::new(a_la_vez));
        self.publicador.runtime.spawn(async move {
            while let Some((id, cancelar)) = recibo.recv().await {
                let hueco = tokio::select! {
                    h = huecos.clone().acquire_owned() => h,
                    // Cancelado en la cola: su estado ya se publicó.
                    _ = cancelar.cancelled() => continue,
                };
                let Ok(hueco) = hueco else { break };
                if cancelar.is_cancelled() {
                    continue;
                }
                tokio::spawn(correr(publicador.clone(), id, cancelar, hueco));
            }
        });
        envio
    }

    /// Los trabajos, en el orden en que se pidieron.
    pub fn listar(&self) -> Vec<Trabajo> {
        let mapa = self.publicador.mapa();
        mapa.orden
            .iter()
            .filter_map(|id| Some(mapa.fichas.get(id)?.trabajo.clone()))
            .collect()
    }

    pub fn obtener(&self, id: &str) -> Option<Trabajo> {
        self.publicador
            .mapa()
            .fichas
            .get(id)
            .map(|f| f.trabajo.clone())
    }

    /// La descarga sin terminar de un modelo, si la hay.
    pub fn descarga_de(&self, modelo_id: &str) -> Option<String> {
        self.listar()
            .into_iter()
            .find(|t| {
                t.tipo == TipoTrabajo::Descarga
                    && !t.estado.terminado()
                    && t.modelo_id.as_deref() == Some(modelo_id)
            })
            .map(|t| t.id)
    }

    pub fn cancelar(&self, id: &str) -> bool {
        self.detener(id, false)
    }

    /// Solo descargas: se detiene y conserva lo bajado para seguir después.
    pub fn pausar(&self, id: &str) -> bool {
        self.detener(id, true)
    }

    /// Al cerrar la app.
    pub fn cancelar_todos(&self) {
        for t in self.listar() {
            self.cancelar(&t.id);
        }
    }

    fn detener(&self, id: &str, pausar: bool) -> bool {
        let mut mapa = self.publicador.mapa();
        let Some(f) = mapa.fichas.get_mut(id) else {
            return false;
        };
        if f.trabajo.estado.terminado() || (pausar && f.trabajo.tipo != TipoTrabajo::Descarga) {
            return false;
        }
        f.pausar = pausar;
        f.cancelar.cancel();
        let mut sin_hacer = None;
        if f.trabajo.estado == EstadoTrabajo::EnCola {
            // Lo que tuviera reservado queda libre ya, sin esperar su turno.
            sin_hacer = f.hacer.take();
            marcar_detenido(&mut f.trabajo, pausar);
            self.publicador.avisar(f);
        }
        drop(mapa);
        drop(sin_hacer);
        true
    }
}

fn marcar_detenido(t: &mut Trabajo, pausado: bool) {
    let (estado, mensaje) = if pausado {
        (EstadoTrabajo::Pausado, "En pausa")
    } else {
        (EstadoTrabajo::Cancelado, "Cancelado")
    };
    t.estado = estado;
    t.mensaje = mensaje.to_string();
}

async fn correr(
    publicador: Arc<Publicador>,
    id: String,
    cancelar: CancellationToken,
    _hueco: OwnedSemaphorePermit,
) {
    let hacer = {
        let mut mapa = publicador.mapa();
        let Some(f) = mapa.fichas.get_mut(&id) else {
            return;
        };
        if f.trabajo.estado != EstadoTrabajo::EnCola {
            return;
        }
        let Some(hacer) = f.hacer.take() else {
            return;
        };
        f.trabajo.estado = EstadoTrabajo::EnMarcha;
        f.trabajo.mensaje = "Empezando".to_string();
        publicador.avisar(f);
        hacer
    };
    let contexto = Contexto {
        destino: Some((publicador.clone(), id.clone())),
        cancelar: cancelar.clone(),
    };
    // En otra tarea, para que un fallo grave no deje el trabajo colgado.
    let mut tarea = tokio::spawn(async move { hacer(contexto).await });
    let fin = tokio::select! {
        fin = &mut tarea => Some(fin),
        _ = cancelar.cancelled() => tokio::time::timeout(GRACIA, &mut tarea).await.ok(),
    };
    if fin.is_none() {
        tarea.abort();
        let _ = tarea.await;
    }
    let salida = match fin {
        None => Err(Error::Cancelado),
        Some(Ok(salida)) => salida,
        Some(Err(_)) => Err(Error::nuevo(
            "Algo falló por dentro mientras se hacía el trabajo.",
        )),
    };

    let mut mapa = publicador.mapa();
    let Some(f) = mapa.fichas.get_mut(&id) else {
        return;
    };
    match salida {
        Ok(resultado) => {
            f.trabajo.estado = EstadoTrabajo::Listo;
            f.trabajo.progreso = Some(1.0);
            f.trabajo.mensaje = "Listo".to_string();
            f.trabajo.resultado = Some(resultado);
        }
        Err(_) if cancelar.is_cancelled() => marcar_detenido(&mut f.trabajo, f.pausar),
        Err(Error::Cancelado) => marcar_detenido(&mut f.trabajo, false),
        Err(e) => {
            f.trabajo.estado = EstadoTrabajo::Error;
            f.trabajo.mensaje = "No se pudo terminar".to_string();
            f.trabajo.error = Some(e.to_string());
        }
    }
    publicador.avisar(f);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    async fn hasta_terminar(t: &Trabajos, id: &str) -> Trabajo {
        for _ in 0..1000 {
            let x = t.obtener(id).unwrap();
            if x.estado.terminado() {
                return x;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no terminó")
    }

    #[tokio::test]
    async fn avisos_limitados_y_estado_final() {
        let t = Trabajos::nuevo();
        let mut avisos = t.suscribir();
        let id = t.encolar(TipoTrabajo::Voz, "voz", None, |ctx| async move {
            for i in 0..50 {
                ctx.progreso(Some(i as f32 / 50.0), "va");
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            Ok(ResultadoTrabajo::default())
        });
        let inicio = Instant::now();
        hasta_terminar(&t, &id).await;
        let segundos = inicio.elapsed().as_secs_f32();
        let mut recibidos = Vec::new();
        while let Ok(a) = avisos.try_recv() {
            recibidos.push(a);
        }
        assert_eq!(recibidos.last().unwrap().estado, EstadoTrabajo::Listo);
        // En cola, en marcha, final y, como mucho, 10 por segundo.
        assert!(recibidos.len() <= 4 + (segundos * 10.0).ceil() as usize, "{}", recibidos.len());
    }

    #[tokio::test]
    async fn la_ia_va_de_uno_en_uno_y_se_puede_cancelar() {
        let t = Trabajos::nuevo();
        let uno = t.encolar(TipoTrabajo::Imagen, "1", None, |ctx| async move {
            ctx.al_cancelar().await;
            Err(Error::Cancelado)
        });
        let dos = t.encolar(TipoTrabajo::Video, "2", None, |_| async {
            Ok(ResultadoTrabajo::default())
        });
        let tres = t.encolar(TipoTrabajo::Voz, "3", None, |_| async {
            Err(Error::nuevo("falló"))
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(t.obtener(&uno).unwrap().estado, EstadoTrabajo::EnMarcha);
        assert_eq!(t.obtener(&dos).unwrap().estado, EstadoTrabajo::EnCola);
        assert!(!t.pausar(&uno), "solo las descargas se pausan");
        assert!(t.cancelar(&dos));
        assert!(t.cancelar(&uno));
        assert_eq!(hasta_terminar(&t, &uno).await.estado, EstadoTrabajo::Cancelado);
        assert_eq!(hasta_terminar(&t, &dos).await.estado, EstadoTrabajo::Cancelado);
        let x = hasta_terminar(&t, &tres).await;
        assert_eq!((x.estado, x.error.as_deref()), (EstadoTrabajo::Error, Some("falló")));
        assert!(!t.cancelar(&tres));
    }

    #[tokio::test]
    async fn cancelar_en_cola_suelta_el_trabajo_al_momento() {
        let t = Trabajos::nuevo();
        let espera = |ctx: Contexto| async move {
            ctx.al_cancelar().await;
            Err(Error::Cancelado)
        };
        t.encolar(TipoTrabajo::Voz, "1", None, espera);
        t.encolar(TipoTrabajo::Voz, "2", None, espera);
        // El tercero está detrás de otro que también espera su turno.
        let guardado = Arc::new(());
        let suyo = guardado.clone();
        let tres = t.encolar(TipoTrabajo::Proyecto, "3", None, |_| async move {
            drop(suyo);
            Ok(ResultadoTrabajo::default())
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(t.cancelar(&tres));
        assert_eq!(Arc::strong_count(&guardado), 1);
        t.cancelar_todos();
    }

    #[tokio::test]
    async fn dos_descargas_a_la_vez_y_pausa() {
        let t = Trabajos::nuevo();
        let ids: Vec<_> = (0..3)
            .map(|i| {
                t.encolar(TipoTrabajo::Descarga, "d", Some(format!("m{i}")), |ctx| async move {
                    ctx.al_cancelar().await;
                    Err(Error::Cancelado)
                })
            })
            .collect();
        tokio::time::sleep(Duration::from_millis(50)).await;
        let estados: Vec<_> = t.listar().iter().map(|x| x.estado).collect();
        use EstadoTrabajo::{Cancelado, EnCola, EnMarcha, Pausado};
        assert_eq!(estados, [EnMarcha, EnMarcha, EnCola]);
        assert_eq!(t.descarga_de("m2").as_ref(), Some(&ids[2]));
        assert!(t.pausar(&ids[0]));
        assert_eq!(hasta_terminar(&t, &ids[0]).await.estado, Pausado);
        t.cancelar_todos();
        for id in &ids[1..] {
            assert_eq!(hasta_terminar(&t, id).await.estado, Cancelado);
        }
    }
}
