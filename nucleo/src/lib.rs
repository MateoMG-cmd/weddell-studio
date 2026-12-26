//! Núcleo de Weddell Rustudio: todo lo que no depende de la interfaz.

pub mod ajustes;
pub mod archivos;
pub mod catalogo;
pub mod descargas;
pub mod equipo;
mod error;
pub mod historial;
pub mod medios;
pub mod motores;
pub mod novedades;
pub mod nube;
pub mod propias;
pub mod proyectos;
pub mod recomendador;
pub mod rutas;
pub mod tareas;
pub mod trabajos;

pub use error::{Error, Resultado};

#[cfg(test)]
mod pruebas;
