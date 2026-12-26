//! Motores y modelos disponibles. Los datos viven en `catalogo.json`.

use std::collections::HashSet;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::equipo::{Equipo, Marca, So};
use crate::{Error, Resultado};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Apartado {
    Voz,
    Clonar,
    Transcribir,
    Traducir,
    Imagen,
    Video,
}

impl Apartado {
    pub const TODOS: [Apartado; 6] = [
        Apartado::Voz,
        Apartado::Clonar,
        Apartado::Transcribir,
        Apartado::Traducir,
        Apartado::Imagen,
        Apartado::Video,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aceleracion {
    Cpu,
    Vulkan,
    Cuda,
    Metal,
}

impl Aceleracion {
    pub fn nombre(self) -> &'static str {
        match self {
            Aceleracion::Cpu => "cpu",
            Aceleracion::Vulkan => "vulkan",
            Aceleracion::Cuda => "cuda",
            Aceleracion::Metal => "metal",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RendimientoCpu {
    Bien,
    Lento,
    #[default]
    No,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archivo {
    /// Vacía en los archivos locales del usuario.
    pub url: String,
    /// Relativo a `modelos/` (con `/`), o absoluto si es un archivo del usuario.
    pub destino: String,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// difusion, vae, texto, clip_l, t5, lora, modelo, paquete...
    pub rol: String,
}

impl Archivo {
    pub fn es_local(&self) -> bool {
        self.url.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variante {
    pub so: So,
    pub arquitectura: String,
    pub aceleracion: Aceleracion,
    pub archivos: Vec<Archivo>,
    pub ejecutable: String,
    /// Solo si no es la del motor (por ejemplo, un paquete GPL).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licencia: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Motor {
    pub id: String,
    pub nombre: String,
    pub version: String,
    pub licencia: String,
    /// Va dentro de la app: no hay nada que descargar.
    #[serde(default)]
    pub integrado: bool,
    /// Sus variantes de tarjeta solo se usan con una dedicada o con Apple: con
    /// una integrada se queda en el procesador.
    #[serde(default)]
    pub solo_dedicada: bool,
    pub variantes: Vec<Variante>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Modelo {
    pub id: String,
    pub apartado: Apartado,
    pub nombre: String,
    pub resumen: String,
    pub motor: String,
    pub archivos: Vec<Archivo>,
    pub licencia: String,
    pub comercial: bool,
    #[serde(default)]
    pub idiomas: Vec<String>,
    pub calidad: u8,
    pub velocidad: u8,
    pub vram_min_gb: f32,
    pub vram_ideal_gb: f32,
    pub ram_min_gb: f32,
    pub cpu: RendimientoCpu,
    pub aceleraciones: Vec<Aceleracion>,
    /// Libre según el motor.
    #[serde(default)]
    pub opciones: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub propia: bool,
    /// Otros motores que hacen falta (por ejemplo, ffmpeg).
    #[serde(default)]
    pub auxiliares: Vec<String>,
    /// Todavía sin verificar: no se muestra ni se recomienda.
    #[serde(default)]
    pub oculto: bool,
    /// Funciona, pero es experimental: la interfaz lo dice.
    #[serde(default)]
    pub beta: bool,
}

impl Modelo {
    pub fn bytes_total(&self) -> u64 {
        self.archivos.iter().map(|a| a.bytes).sum()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalogo {
    pub motores: Vec<Motor>,
    pub modelos: Vec<Modelo>,
}

impl Catalogo {
    /// El catálogo que viene dentro de la app.
    pub fn incluido() -> Resultado<Catalogo> {
        Catalogo::desde_json(include_str!("../catalogo.json"))
    }

    pub fn desde_json(json: &str) -> Resultado<Catalogo> {
        let c: Catalogo = serde_json::from_str(json)?;
        c.validar()?;
        Ok(c)
    }

    pub fn motor(&self, id: &str) -> Option<&Motor> {
        self.motores.iter().find(|m| m.id == id)
    }

    pub fn modelo(&self, id: &str) -> Option<&Modelo> {
        self.modelos.iter().find(|m| m.id == id)
    }

    /// Añade los modelos del usuario, sin pisar los que ya hay.
    pub fn con_propios(mut self, propios: Vec<Modelo>) -> Catalogo {
        for m in propios {
            if self.modelo(&m.id).is_none() {
                self.modelos.push(m);
            }
        }
        self
    }

    fn validar(&self) -> Resultado<()> {
        let mal = |que: String| Err(Error::nuevo(format!("El catálogo tiene un error: {que}.")));
        let mut ids = HashSet::new();
        for m in &self.modelos {
            if !ids.insert(&m.id) {
                return mal(format!("el modelo «{}» está repetido", m.id));
            }
            if std::iter::once(&m.motor)
                .chain(&m.auxiliares)
                .any(|id| self.motor(id).is_none())
            {
                return mal(format!("el modelo «{}» pide un motor que no existe", m.id));
            }
            for a in &m.archivos {
                if !destino_seguro(&a.destino) || !a.url.starts_with("https://") {
                    return mal(format!("archivo no válido en «{}»", m.id));
                }
            }
        }
        for motor in &self.motores {
            for a in motor.variantes.iter().flat_map(|v| &v.archivos) {
                if !destino_seguro(&a.destino) || !a.url.starts_with("https://") {
                    return mal(format!("archivo no válido en el motor «{}»", motor.id));
                }
            }
        }
        Ok(())
    }
}

/// Relativo y sin salirse de la carpeta.
fn destino_seguro(destino: &str) -> bool {
    !destino.is_empty()
        && !destino.contains('\\')
        && !destino.contains(':')
        && Path::new(destino)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// Las variantes de un motor que sirven en este sistema.
fn variante<'a>(motor: &'a Motor, e: &Equipo, acel: Aceleracion) -> Option<&'a Variante> {
    motor
        .variantes
        .iter()
        .find(|v| v.so == e.so && v.arquitectura == e.arquitectura && v.aceleracion == acel)
}

/// La mejor variante del motor para la tarjeta del equipo.
pub fn variante_para<'a>(motor: &'a Motor, equipo: &Equipo) -> Option<&'a Variante> {
    let gpu = equipo
        .principal()
        .filter(|g| !(motor.solo_dedicada && g.integrada && g.marca != Marca::Apple));
    let preferidas: &[Aceleracion] = match gpu.map(|g| g.marca) {
        Some(Marca::Nvidia) => &[Aceleracion::Cuda, Aceleracion::Vulkan],
        Some(Marca::Amd | Marca::Intel) => &[Aceleracion::Vulkan],
        Some(Marca::Apple) => &[Aceleracion::Metal],
        _ => &[],
    };
    preferidas
        .iter()
        .chain(&[Aceleracion::Cpu])
        .find_map(|&a| variante(motor, equipo, a))
}

/// Lo que hay que tener instalado: la variante adecuada y, además, la de
/// procesador como respaldo (si existe).
pub fn variantes_necesarias<'a>(motor: &'a Motor, equipo: &Equipo) -> Vec<&'a Variante> {
    let mut v: Vec<&Variante> = variante_para(motor, equipo).into_iter().collect();
    if let Some(cpu) = variante(motor, equipo, Aceleracion::Cpu) {
        if v.iter().all(|x| x.aceleracion != Aceleracion::Cpu) {
            v.push(cpu);
        }
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::equipo;

    #[test]
    fn catalogo_incluido_es_valido() {
        let c = Catalogo::incluido().unwrap();
        assert_eq!(c.modelos.len(), 19);
        for m in &c.modelos {
            assert!(m.comercial && !m.propia && m.bytes_total() > 0, "{}", m.id);
        }
        // Los archivos compartidos tienen la misma dirección y tamaño.
        let todos: Vec<_> = c.modelos.iter().flat_map(|m| &m.archivos).collect();
        for a in &todos {
            for b in todos.iter().filter(|b| b.destino == a.destino) {
                assert_eq!((&a.url, a.bytes), (&b.url, b.bytes));
            }
        }
        for a in c.motores.iter().flat_map(|m| &m.variantes).flat_map(|v| &v.archivos) {
            assert_eq!(a.sha256.as_deref().map(str::len), Some(64), "{}", a.url);
        }
    }

    #[test]
    fn variante_segun_la_tarjeta() {
        let c = Catalogo::incluido().unwrap();
        let m = c.motor("sdcpp").unwrap();
        let acel = |e: &Equipo| {
            variantes_necesarias(m, e)
                .iter()
                .map(|v| v.aceleracion)
                .collect::<Vec<_>>()
        };
        use Aceleracion::*;
        assert_eq!(acel(&equipo::rtx3060()), [Cuda, Cpu]);
        assert_eq!(acel(&equipo::amd_integrada()), [Vulkan, Cpu]);
        assert_eq!(acel(&equipo::sin_gpu()), [Cpu]);
        assert_eq!(acel(&equipo::mac_m2()), [Metal]);
        let mut linux = equipo::rtx3060();
        linux.so = So::Linux;
        assert_eq!(acel(&linux), [Vulkan, Cpu]);
    }

    #[test]
    fn variantes_con_amd_intel_y_apple() {
        let c = Catalogo::incluido().unwrap();
        let primera = |motor: &str, e: &Equipo| {
            let v = variante_para(c.motor(motor).unwrap(), e).unwrap();
            (v.aceleracion, v.ejecutable.clone())
        };
        use Aceleracion::*;
        for so in [So::Windows, So::Linux] {
            for e in [equipo::rx6600(), equipo::rx7900xtx(), equipo::arc_b580()] {
                let e = equipo::en(e, so);
                for motor in ["sdcpp", "llamacpp", "crispasr"] {
                    assert_eq!(primera(motor, &e).0, Vulkan, "{motor} {so:?} {}", e.cpu);
                }
                let (a, programa) = primera("whispercpp", &e);
                assert!(a == Vulkan && programa.starts_with("crispasr"), "{programa}");
            }
            // La integrada dibuja con Vulkan, pero transcribe con el procesador.
            let apu = equipo::en(equipo::radeon_780m(), so);
            assert_eq!(primera("sdcpp", &apu).0, Vulkan);
            let (a, programa) = primera("whispercpp", &apu);
            assert!(a == Cpu && programa.contains("whisper-cli"), "{programa}");
        }
        for e in [equipo::mac_m1(), equipo::mac_m4_pro()] {
            for motor in ["sdcpp", "llamacpp", "crispasr", "whispercpp", "ffmpeg"] {
                let v = variante_para(c.motor(motor).unwrap(), &e);
                let acel = v.map(|v| v.aceleracion);
                let espera = if motor == "ffmpeg" { Cpu } else { Metal };
                assert_eq!(acel, Some(espera), "{motor}");
            }
        }
        let nvidia = equipo::en(equipo::rtx3060(), So::Linux);
        assert_eq!(primera("llamacpp", &nvidia).0, Cuda);
        assert_eq!(primera("crispasr", &nvidia).0, Cuda);
        assert_eq!(primera("sdcpp", &nvidia).0, Vulkan);
    }

    #[test]
    fn destinos_que_se_salen_no_valen() {
        for d in ["../x", "a/../../x", "/etc/x", "C:/x", "a\\b", ""] {
            assert!(!destino_seguro(d), "{d}");
        }
        assert!(destino_seguro("compartidos/vae.safetensors"));
    }
}
