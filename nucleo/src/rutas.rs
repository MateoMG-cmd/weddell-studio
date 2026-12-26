//! Dónde se guardan las cosas del usuario.

use std::path::{Path, PathBuf};

use crate::catalogo::{Aceleracion, Archivo};
use crate::Resultado;

/// Subcarpetas de `salidas/`.
pub const SALIDAS: [&str; 6] =
    ["voz", "transcripciones", "doblajes", "imagenes", "videos", "proyectos"];

#[derive(Debug, Clone)]
pub struct Rutas {
    base: PathBuf,
}

impl Rutas {
    pub fn nuevas(base: impl Into<PathBuf>) -> Self {
        Rutas { base: base.into() }
    }

    /// `WEDDELL_DATOS` si existe; si no, `<data_local_dir>/WeddellRustudio`.
    pub fn del_sistema() -> Self {
        let base = std::env::var_os("WEDDELL_DATOS")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                dirs::data_local_dir()
                    .unwrap_or_else(std::env::temp_dir)
                    .join("WeddellRustudio")
            });
        // Absoluta, para que no dependa de desde dónde se abra la app.
        let base = std::path::absolute(&base).unwrap_or(base);
        Rutas { base }
    }

    pub fn base(&self) -> &Path {
        &self.base
    }
    pub fn motores(&self) -> PathBuf {
        self.base.join("motores")
    }
    /// `motores/<id>-<aceleracion>/`
    pub fn motor(&self, id: &str, aceleracion: Aceleracion) -> PathBuf {
        self.motores().join(format!("{id}-{}", aceleracion.nombre()))
    }
    pub fn modelos(&self) -> PathBuf {
        self.base.join("modelos")
    }
    /// Ruta de un archivo de modelo. Los archivos locales del usuario tienen
    /// un destino absoluto y se usan desde su sitio.
    pub fn archivo_modelo(&self, archivo: &Archivo) -> PathBuf {
        let destino = Path::new(&archivo.destino);
        if destino.is_absolute() {
            return destino.to_path_buf();
        }
        let mut ruta = self.modelos();
        ruta.extend(archivo.destino.split('/'));
        ruta
    }
    pub fn voces(&self) -> PathBuf {
        self.base.join("voces")
    }
    /// Los textos largos, con sus párrafos y audios (ver `proyectos.rs`).
    pub fn proyectos(&self) -> PathBuf {
        self.base.join("proyectos")
    }
    pub fn salidas(&self) -> PathBuf {
        self.base.join("salidas")
    }
    /// Una subcarpeta de `salidas/` (ver [`SALIDAS`]).
    pub fn salida(&self, tipo: &str) -> PathBuf {
        self.salidas().join(tipo)
    }
    pub fn ajustes(&self) -> PathBuf {
        self.base.join("ajustes.json")
    }
    pub fn propias(&self) -> PathBuf {
        self.base.join("propias.json")
    }
    pub fn registro(&self) -> PathBuf {
        self.base.join("registro.txt")
    }

    /// Crea las carpetas que falten.
    pub fn crear(&self) -> Resultado<()> {
        for carpeta in [self.motores(), self.modelos(), self.voces(), self.proyectos()] {
            std::fs::create_dir_all(carpeta)?;
        }
        for tipo in SALIDAS {
            std::fs::create_dir_all(self.salida(tipo))?;
        }
        Ok(())
    }
}

/// Sin el `\\?\` de Windows, que la interfaz y el Explorador no entienden.
pub(crate) fn sin_prefijo(ruta: PathBuf) -> PathBuf {
    match ruta.to_str().and_then(|t| t.strip_prefix(r"\\?\")) {
        Some(t) => PathBuf::from(t),
        None => ruta,
    }
}

/// Escribe un archivo entero sin dejarlo a medias si algo falla.
pub(crate) fn escribir_seguro(ruta: &Path, contenido: &[u8]) -> Resultado<()> {
    if let Some(padre) = ruta.parent() {
        std::fs::create_dir_all(padre)?;
    }
    let mut temporal = ruta.as_os_str().to_owned();
    temporal.push(".tmp");
    let temporal = PathBuf::from(temporal);
    std::fs::write(&temporal, contenido)?;
    std::fs::rename(&temporal, ruta)?;
    Ok(())
}
