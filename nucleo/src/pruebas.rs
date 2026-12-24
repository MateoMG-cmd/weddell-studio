//! Ayudas compartidas por las pruebas.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Carpeta temporal vacía y única.
pub fn carpeta(nombre: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let ruta = std::env::temp_dir().join("weddell-pruebas").join(format!(
        "{} {}-{}-{nombre}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed),
        std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos()
    ));
    std::fs::create_dir_all(&ruta).unwrap();
    ruta
}

pub mod equipo {
    use crate::equipo::{elegir_principal, nivel, Equipo, Gpu, Marca, So};

    fn crear(cpu: &str, so: So, ram_gb: f32, gpu: Option<(&str, Marca, f32)>) -> Equipo {
        let gpus: Vec<Gpu> = gpu
            .into_iter()
            .map(|(nombre, marca, vram_gb)| Gpu {
                nombre: nombre.into(),
                marca,
                vram_gb,
                integrada: marca == Marca::Apple
                    || (matches!(marca, Marca::Amd | Marca::Intel) && vram_gb < 2.5),
            })
            .collect();
        let mut e = Equipo {
            so,
            arquitectura: if so == So::Macos { "aarch64" } else { "x86_64" }.into(),
            cpu: cpu.into(),
            nucleos: 8,
            hilos: 16,
            ram_gb,
            ram_libre_gb: ram_gb / 2.0,
            disco_libre_gb: 500.0,
            gpu_principal: elegir_principal(&gpus),
            gpus,
            ..Default::default()
        };
        e.nivel = nivel(&e);
        e
    }

    pub fn sin_gpu() -> Equipo {
        crear("8 GB sin tarjeta", So::Windows, 7.8, None)
    }
    pub fn amd_integrada() -> Equipo {
        let g = ("AMD Radeon(TM) Graphics", Marca::Amd, 0.5);
        crear("16 GB AMD integrada", So::Windows, 15.3, Some(g))
    }
    pub fn gtx1650() -> Equipo {
        let g = ("NVIDIA GeForce GTX 1650", Marca::Nvidia, 4.0);
        crear("GTX 1650", So::Windows, 15.9, Some(g))
    }
    pub fn rtx3060() -> Equipo {
        let g = ("NVIDIA GeForce RTX 3060", Marca::Nvidia, 12.0);
        crear("RTX 3060", So::Windows, 31.9, Some(g))
    }
    pub fn rtx4090() -> Equipo {
        let g = ("NVIDIA GeForce RTX 4090", Marca::Nvidia, 23.6);
        crear("RTX 4090", So::Windows, 63.8, Some(g))
    }
    pub fn mac_m2() -> Equipo {
        let g = ("Apple M2", Marca::Apple, 16.0);
        crear("Mac M2", So::Macos, 16.0, Some(g))
    }
    pub fn rx6600() -> Equipo {
        let g = ("AMD Radeon RX 6600", Marca::Amd, 8.0);
        crear("RX 6600", So::Windows, 15.9, Some(g))
    }
    pub fn rx7900xtx() -> Equipo {
        let g = ("AMD Radeon RX 7900 XTX", Marca::Amd, 24.0);
        crear("RX 7900 XTX", So::Windows, 63.8, Some(g))
    }
    pub fn arc_b580() -> Equipo {
        let g = ("Intel Arc B580", Marca::Intel, 12.0);
        crear("Arc B580", So::Windows, 31.9, Some(g))
    }
    /// APU con 4 GB reservados en el BIOS: por tamaño parecería dedicada.
    pub fn radeon_780m() -> Equipo {
        let g = ("AMD Radeon 780M", Marca::Amd, 4.0);
        let mut e = crear("Radeon 780M", So::Windows, 27.8, Some(g));
        e.gpus[0].integrada = true;
        e.nivel = nivel(&e);
        e
    }
    pub fn mac_m1() -> Equipo {
        let g = ("Apple M1", Marca::Apple, 8.0);
        crear("Mac M1", So::Macos, 8.0, Some(g))
    }
    pub fn mac_m4_pro() -> Equipo {
        let g = ("Apple M4 Pro", Marca::Apple, 24.0);
        crear("Mac M4 Pro", So::Macos, 24.0, Some(g))
    }
    /// El mismo equipo con otro sistema.
    pub fn en(mut e: Equipo, so: So) -> Equipo {
        e.so = so;
        e
    }
    pub fn disco_lleno() -> Equipo {
        let mut e = rtx3060();
        e.cpu = "disco lleno".into();
        e.disco_libre_gb = 1.5;
        e
    }
}

#[derive(Debug, Clone)]
pub struct Pedido {
    pub ruta: String,
    /// Nombres en minúsculas.
    cabeceras: Vec<(String, String)>,
}

impl Pedido {
    pub fn cabecera(&self, nombre: &str) -> Option<&str> {
        self.cabeceras
            .iter()
            .find(|(n, _)| n == nombre)
            .map(|(_, v)| v.as_str())
    }
}

pub struct Respuesta {
    pub estado: u16,
    pub cabeceras: Vec<(String, String)>,
    pub cuerpo: Vec<u8>,
    /// Envía solo estos bytes y corta la conexión.
    pub cortar: Option<usize>,
    /// Envía `cortar` bytes y se queda callado.
    pub colgar: bool,
}

impl Respuesta {
    pub fn nueva(estado: u16, cuerpo: Vec<u8>) -> Respuesta {
        Respuesta {
            estado,
            cabeceras: Vec::new(),
            cuerpo,
            cortar: None,
            colgar: false,
        }
    }
    pub fn bien(cuerpo: Vec<u8>) -> Respuesta {
        Respuesta::nueva(200, cuerpo)
    }
    pub fn con(mut self, nombre: &str, valor: impl Into<String>) -> Respuesta {
        self.cabeceras.push((nombre.into(), valor.into()));
        self
    }
}

pub struct Servidor {
    pub base: String,
    pedidos: Arc<Mutex<Vec<Pedido>>>,
}

impl Servidor {
    pub fn pedidos(&self) -> Vec<Pedido> {
        self.pedidos.lock().unwrap().clone()
    }
}

/// Servidor HTTP mínimo en 127.0.0.1; una petición por conexión.
pub async fn servidor(
    responder: impl Fn(&Pedido) -> Respuesta + Send + Sync + 'static,
) -> Servidor {
    let escucha = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", escucha.local_addr().unwrap());
    let pedidos = Arc::new(Mutex::new(Vec::new()));
    let (anotar, responder) = (pedidos.clone(), Arc::new(responder));
    tokio::spawn(async move {
        while let Ok((mut c, _)) = escucha.accept().await {
            let (anotar, responder) = (anotar.clone(), responder.clone());
            tokio::spawn(async move {
                let mut leido = Vec::new();
                let mut trozo = [0; 4096];
                while !leido.windows(4).any(|v| v == b"\r\n\r\n") {
                    match c.read(&mut trozo).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => leido.extend_from_slice(&trozo[..n]),
                    }
                }
                let texto = String::from_utf8_lossy(&leido);
                let mut lineas = texto.lines();
                let ruta = lineas.next().unwrap_or("").split(' ').nth(1).unwrap_or("");
                let pedido = Pedido {
                    ruta: ruta.to_string(),
                    cabeceras: lineas
                        .filter_map(|l| l.split_once(": "))
                        .map(|(n, v)| (n.to_lowercase(), v.to_string()))
                        .collect(),
                };
                let r = responder(&pedido);
                anotar.lock().unwrap().push(pedido);
                let mut cabeza = format!(
                    "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n",
                    r.estado,
                    r.cuerpo.len()
                );
                for (n, v) in &r.cabeceras {
                    cabeza.push_str(&format!("{n}: {v}\r\n"));
                }
                cabeza.push_str("\r\n");
                let hasta = r.cortar.unwrap_or(r.cuerpo.len()).min(r.cuerpo.len());
                let _ = c.write_all(cabeza.as_bytes()).await;
                let _ = c.write_all(&r.cuerpo[..hasta]).await;
                let _ = c.flush().await;
                if r.colgar {
                    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                }
                let _ = c.shutdown().await;
            });
        }
    });
    Servidor { base, pedidos }
}
