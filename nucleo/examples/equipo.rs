//! Muestra el equipo real y la IA recomendada para cada apartado.

use weddell_nucleo::catalogo::{Apartado, Catalogo};
use weddell_nucleo::equipo::detectar;
use weddell_nucleo::recomendador::{evaluar, recomendar};
use weddell_nucleo::rutas::Rutas;

fn main() -> weddell_nucleo::Resultado<()> {
    let equipo = detectar(Rutas::del_sistema().base());
    println!("{}", serde_json::to_string_pretty(&equipo)?);
    let catalogo = Catalogo::incluido()?;
    for apartado in Apartado::TODOS {
        if !catalogo.modelos.iter().any(|m| m.apartado == apartado) {
            println!("\n{apartado:?}: todavía sin modelos en el catálogo.");
            continue;
        }
        match recomendar(apartado, &catalogo.modelos, &equipo) {
            Some(id) => println!("\n{apartado:?}: recomendada {id}"),
            None => println!("\n{apartado:?}: nada alcanza en este equipo."),
        }
        for m in catalogo.modelos.iter().filter(|m| m.apartado == apartado) {
            let e = evaluar(m, &equipo);
            println!("  {:<18} {:?} ({:?}): {}", m.id, e.estado, e.donde, e.motivo);
        }
    }
    Ok(())
}
