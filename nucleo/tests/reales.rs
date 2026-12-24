//! Con motores y servicios reales. No corren solas:
//! `WEDDELL_DATOS=<carpeta> cargo test --test reales -- --ignored --nocapture`

use weddell_nucleo::catalogo::{Apartado, Catalogo};
use weddell_nucleo::descargas::Descargador;
use weddell_nucleo::equipo;
use weddell_nucleo::rutas::Rutas;
use weddell_nucleo::tareas::{traducir, voz, Entorno};
use weddell_nucleo::trabajos::Contexto;

fn entorno() -> Entorno {
    let rutas = Rutas::del_sistema();
    rutas.crear().unwrap();
    Entorno {
        equipo: equipo::detectar(rutas.base()),
        rutas,
        catalogo: Catalogo::incluido().unwrap(),
        elegidos: Default::default(),
        voz: voz::MotorVoz::propio(),
        nube: weddell_nucleo::nube::Nube::nueva(""),
    }
}

#[tokio::test]
#[ignore = "descarga más de 1 GB"]
async fn traduccion_real() {
    let env = entorno();
    let ctx = Contexto::suelto();
    Descargador::nuevo("")
        .unwrap()
        .modelo(&env.rutas, &env.catalogo, "hy-mt2-1.8b", &env.equipo, &ctx)
        .await
        .unwrap();
    let modelo = env.modelo(Apartado::Traducir, None).unwrap();
    let inicio = std::time::Instant::now();
    let mut avisos = Vec::new();
    let t = traducir::Traductor::arrancar(&env, modelo, &mut avisos, &ctx)
        .await
        .unwrap();
    println!("carga: {:?}; avisos: {avisos:?}", inicio.elapsed());
    for (texto, destino) in [
        ("Mañana por la mañana grabaremos el último capítulo en la montaña.", "en"),
        ("The lighthouse keeper left a warm cup of coffee on the table.", "es"),
    ] {
        let inicio = std::time::Instant::now();
        let r = t.traducir(texto, destino, &ctx).await.unwrap();
        println!("{texto}\n  -> [{destino}] {r}  ({:?})", inicio.elapsed());
    }
    t.cerrar().await;
}

#[tokio::test]
#[ignore = "usa la cuota de la nube"]
async fn imagen_en_la_nube_real() {
    let env = entorno();
    let salida = env.rutas.salida("imagenes");
    let inicio = std::time::Instant::now();
    let r = env
        .nube
        .imagen("un faro junto al mar", 7, 1024, 1024, &salida, &Contexto::suelto())
        .await;
    match r {
        Ok(p) => println!(
            "{} ({} bytes) en {:?}",
            p.display(),
            std::fs::metadata(&p).unwrap().len(),
            inicio.elapsed()
        ),
        Err(e) => panic!("{e}"),
    }
}
