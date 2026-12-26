//! Los trabajos de IA.

pub mod clonar;
pub mod doblar;
pub mod imagen;
pub mod muestra;
pub mod pocket;
pub mod proyecto;
pub mod traducir;
pub mod transcribir;
pub mod video;
pub mod voz;

use crate::catalogo::{Apartado, Catalogo, Modelo};
use crate::descargas::listo_para_usar;
use crate::equipo::Equipo;
use crate::recomendador::{evaluar_con, recomendar_con, Estado};
use crate::rutas::Rutas;
use crate::trabajos::ResultadoTrabajo;
use crate::{Error, Resultado};

/// Todo lo que necesita un trabajo.
#[derive(Clone)]
pub struct Entorno {
    pub rutas: Rutas,
    pub catalogo: Catalogo,
    pub equipo: Equipo,
    /// Modelo que el usuario eligió en cada apartado.
    pub elegidos: std::collections::BTreeMap<Apartado, String>,
    pub voz: voz::MotorVoz,
    pub nube: crate::nube::Nube,
}

pub(crate) fn nombre_apartado(a: Apartado) -> &'static str {
    match a {
        Apartado::Voz => "Texto a voz",
        Apartado::Clonar => "Clonar voz",
        Apartado::Transcribir => "Transcribir",
        Apartado::Traducir => "Traducir",
        Apartado::Imagen => "Crear imagen",
        Apartado::Video => "Crear video",
    }
}

impl Entorno {
    /// El modelo que toca usar: el pedido, el elegido, el recomendado o
    /// cualquiera que esté instalado.
    pub fn modelo(&self, apartado: Apartado, pedido: Option<&str>) -> Resultado<&Modelo> {
        self.modelo_que(apartado, pedido, |_| true)
    }

    /// Como [`Entorno::modelo`], entre los que cumplan `sirve`.
    pub(crate) fn modelo_que(
        &self,
        apartado: Apartado,
        pedido: Option<&str>,
        sirve: impl Fn(&Modelo) -> bool,
    ) -> Resultado<&Modelo> {
        let listo = |m: &Modelo| {
            m.apartado == apartado
                && !m.oculto
                && sirve(m)
                && listo_para_usar(&self.rutas, &self.catalogo, m, &self.equipo)
        };
        let por_id = |id: &str| self.catalogo.modelo(id).filter(|m| listo(m));
        if let Some(id) = pedido.filter(|i| !i.is_empty()) {
            return por_id(id).ok_or_else(|| {
                Error::nuevo("Esa IA todavía no está instalada. Descárgala primero.")
            });
        }
        let modelos = &self.catalogo.modelos;
        self.elegidos
            .get(&apartado)
            .and_then(|id| por_id(id))
            .or_else(|| {
                recomendar_con(apartado, modelos, &self.equipo, |_| 0).and_then(|id| por_id(&id))
            })
            .or_else(|| {
                modelos.iter().find(|m| {
                    listo(m) && evaluar_con(m, &self.equipo, 0).estado != Estado::NoAlcanza
                })
            })
            .or_else(|| modelos.iter().find(|m| listo(m)))
            .ok_or_else(|| {
                Error::nuevo(format!(
                    "Todavía no hay ninguna IA instalada para {}. Descárgala en la Biblioteca.",
                    nombre_apartado(apartado)
                ))
            })
    }

    pub fn ffmpeg(&self) -> Resultado<std::path::PathBuf> {
        crate::motores::ffmpeg(&self.rutas, &self.catalogo, &self.equipo)
    }
}

/// Resultado con archivos y, si los hay, avisos para el usuario.
pub(crate) fn resultado(
    archivos: Vec<std::path::PathBuf>,
    texto: Option<String>,
    mut datos: serde_json::Map<String, serde_json::Value>,
    mut avisos: Vec<String>,
) -> ResultadoTrabajo {
    let mut vistos = std::collections::HashSet::new();
    avisos.retain(|a| vistos.insert(a.clone()));
    if !avisos.is_empty() {
        datos.insert("avisos".into(), avisos.into());
    }
    ResultadoTrabajo {
        archivos,
        texto,
        datos: (!datos.is_empty()).then(|| datos.into()),
    }
}
