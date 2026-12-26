//! Preferencias del usuario (`ajustes.json`).

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalogo::Apartado;
use crate::rutas::escribir_seguro;
use crate::Resultado;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DondeVisual {
    #[default]
    Auto,
    Pc,
    Nube,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tema {
    #[default]
    Sistema,
    Claro,
    Oscuro,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    pub donde_visual: DondeVisual,
    /// Solo se guarda aquí y solo se envía a Hugging Face.
    pub token_hf: String,
    pub tema: Tema,
    pub bienvenida_vista: bool,
    /// La barra lateral se muestra solo con iconos.
    pub lateral_plegado: bool,
    /// No preguntar al abrir si hay una versión nueva de la app.
    pub sin_avisos_version: bool,
    /// Modelo que el usuario eligió en cada apartado.
    pub elegidos: BTreeMap<Apartado, String>,
    /// Ids de las voces marcadas como favoritas.
    pub voces_favoritas: Vec<String>,
}

// A mano, para que el token no acabe en el registro.
impl fmt::Debug for Ajustes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ajustes")
            .field("donde_visual", &self.donde_visual)
            .field("token_hf", &if self.token_hf.is_empty() { "" } else { "***" })
            .field("tema", &self.tema)
            .field("bienvenida_vista", &self.bienvenida_vista)
            .field("lateral_plegado", &self.lateral_plegado)
            .field("sin_avisos_version", &self.sin_avisos_version)
            .field("elegidos", &self.elegidos)
            .field("voces_favoritas", &self.voces_favoritas)
            .finish()
    }
}

impl Ajustes {
    /// Si no existe o está dañado, devuelve los valores por defecto. Uno dañado
    /// se aparta como `ajustes.json.mal` para no perderlo.
    pub fn cargar(ruta: &Path) -> Ajustes {
        let Ok(texto) = std::fs::read_to_string(ruta) else {
            return Ajustes::default();
        };
        serde_json::from_str(texto.trim_start_matches('\u{feff}')).unwrap_or_else(|_| {
            let mut copia = ruta.as_os_str().to_owned();
            copia.push(".mal");
            let _ = std::fs::rename(ruta, copia);
            Ajustes::default()
        })
    }

    pub fn guardar(&self, ruta: &Path) -> Resultado<()> {
        escribir_seguro(ruta, &serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guarda_carga_y_no_muestra_el_token() {
        let d = crate::pruebas::carpeta("ajustes José Núñez");
        let ruta = d.join("ajustes.json");
        assert_eq!(Ajustes::cargar(&ruta), Ajustes::default());
        let mut a = Ajustes {
            token_hf: "secreto-de-prueba".into(),
            tema: Tema::Oscuro,
            ..Default::default()
        };
        a.elegidos.insert(Apartado::Imagen, "sd15-lcm".into());
        a.guardar(&ruta).unwrap();
        a.guardar(&ruta).unwrap();
        assert_eq!(Ajustes::cargar(&ruta), a);
        assert!(!format!("{a:?}").contains("secreto"));
        std::fs::write(&ruta, "{roto").unwrap();
        assert_eq!(Ajustes::cargar(&ruta), Ajustes::default());
        assert!(d.join("ajustes.json.mal").exists());
    }
}
