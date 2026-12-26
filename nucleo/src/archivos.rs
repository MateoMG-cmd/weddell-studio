//! Lo que el usuario ha creado. Solo se toca lo que está dentro de `salidas/`.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::rutas::{Rutas, SALIDAS};
use crate::{Error, Resultado};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivoUsuario {
    pub ruta: PathBuf,
    pub nombre: String,
    /// La subcarpeta: voz, transcripciones, doblajes, imagenes, videos o proyectos.
    pub tipo: String,
    pub bytes: u64,
    /// Segundos desde 1970.
    pub fecha: u64,
}

/// Todo lo de `salidas/`, lo más nuevo primero.
pub fn listar(rutas: &Rutas) -> Resultado<Vec<ArchivoUsuario>> {
    let mut lista = Vec::new();
    for tipo in SALIDAS {
        let Ok(entradas) = std::fs::read_dir(rutas.salida(tipo)) else {
            continue;
        };
        for entrada in entradas.flatten() {
            // `file_type` no sigue enlaces: los enlaces se ignoran.
            if !entrada.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            let Ok(datos) = entrada.metadata() else {
                continue;
            };
            let fecha = datos
                .modified()
                .ok()
                .and_then(|f| f.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            lista.push(ArchivoUsuario {
                ruta: entrada.path(),
                nombre: entrada.file_name().to_string_lossy().into_owned(),
                tipo: tipo.to_string(),
                bytes: datos.len(),
                fecha,
            });
        }
    }
    lista.sort_by(|a, b| b.fecha.cmp(&a.fecha).then_with(|| a.nombre.cmp(&b.nombre)));
    Ok(lista)
}

/// La ruta real de un archivo, solo si está dentro de `salidas/`.
pub fn dentro_de_salidas(rutas: &Rutas, ruta: &Path) -> Resultado<PathBuf> {
    let base = rutas.salidas().canonicalize()?;
    let real = ruta.canonicalize()?;
    if real == base || !real.starts_with(&base) {
        return Err(Error::nuevo(
            "Ese archivo no está en la carpeta de creaciones de Weddell Rustudio.",
        ));
    }
    Ok(real)
}

pub fn borrar(rutas: &Rutas, ruta: &Path) -> Resultado<()> {
    let real = dentro_de_salidas(rutas, ruta)?;
    if !real.is_file() {
        return Err(Error::nuevo("Solo se pueden borrar archivos."));
    }
    std::fs::remove_file(&real)?;
    if real.parent() == rutas.salida("voz").canonicalize().ok().as_deref() {
        crate::historial::olvidar(rutas, &real);
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lista_y_borra_solo_dentro_de_salidas() {
        let d = crate::pruebas::carpeta("archivos de José Núñez");
        let r = Rutas::nuevas(d.join("mis datos"));
        r.crear().unwrap();
        let dentro = r.salida("voz").join("canción número 1.wav");
        std::fs::write(&dentro, b"abc").unwrap();
        let fuera = r.base().join("ajustes.json");
        std::fs::write(&fuera, b"{}").unwrap();

        let lista = listar(&r).unwrap();
        assert_eq!((lista.len(), lista[0].tipo.as_str(), lista[0].bytes), (1, "voz", 3));

        let trampa = r.salidas().join("..").join("ajustes.json");
        for mala in [fuera.clone(), trampa, r.salidas(), r.salida("voz"), d.clone()] {
            assert!(borrar(&r, &mala).is_err(), "{mala:?}");
        }
        assert!(fuera.exists());
        borrar(&r, &dentro).unwrap();
        assert!(!dentro.exists());
    }
}
