//! Con motores y servicios reales. No corren solas:
//! `WEDDELL_DATOS=<carpeta> cargo test --test reales -- --ignored --nocapture`

use weddell_nucleo::catalogo::{Apartado, Catalogo};
use weddell_nucleo::descargas::Descargador;
use weddell_nucleo::equipo;
use weddell_nucleo::medios::leer_wav;
use weddell_nucleo::rutas::Rutas;
use weddell_nucleo::tareas::{muestra, traducir, voz, Entorno};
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

/// Tono medio en Hz: autocorrelación por ventanas, entre 60 y 400 Hz.
fn tono_medio(muestras: &[f32], frecuencia: u32) -> f32 {
    let ventana = frecuencia as usize * 40 / 1000;
    let (menor, mayor) = (frecuencia as usize / 400, frecuencia as usize / 60);
    let mut tonos = Vec::new();
    for trozo in muestras.chunks_exact(ventana + mayor) {
        let base = &trozo[..ventana];
        let energia: f32 = base.iter().map(|x| x * x).sum();
        // Los silencios no cuentan.
        if (energia / ventana as f32).sqrt() < 0.02 {
            continue;
        }
        let parecidos: Vec<f32> = (menor..=mayor)
            .map(|d| {
                let otro = &trozo[d..d + ventana];
                let cruz: f32 = base.iter().zip(otro).map(|(a, b)| a * b).sum();
                let suya: f32 = otro.iter().map(|x| x * x).sum();
                cruz / (energia * suya).sqrt().max(1e-9)
            })
            .collect();
        let tope = parecidos.iter().copied().fold(0.0, f32::max);
        // Sin periodo claro es una consonante sorda.
        if tope < 0.6 {
            continue;
        }
        // El primer pico cercano al mayor, para no caer una octava abajo.
        let Some(mut i) = parecidos.iter().position(|&p| p >= tope * 0.9) else {
            continue;
        };
        while i + 1 < parecidos.len() && parecidos[i + 1] > parecidos[i] {
            i += 1;
        }
        tonos.push(frecuencia as f32 / (menor + i) as f32);
    }
    tonos.sort_by(f32::total_cmp);
    tonos.get(tonos.len() / 2).copied().unwrap_or(0.0)
}

/// Con el Supertonic que haya en `WEDDELL_DATOS`; lo que genera va a una
/// carpeta temporal.
#[tokio::test]
#[ignore = "necesita Supertonic instalado"]
async fn voces_reales_y_su_tono() {
    assert!(std::env::var_os("WEDDELL_DATOS").is_some(), "falta WEDDELL_DATOS");
    let instalado = Rutas::del_sistema();
    let catalogo = Catalogo::incluido().unwrap();
    let modelo = catalogo.modelo("supertonic-3").unwrap();
    let paquete = instalado.archivo_modelo(&modelo.archivos[0]);
    let carpeta = weddell_nucleo::descargas::carpeta_de_paquete(&paquete);
    assert!(carpeta.join(".listo").is_file(), "no está Supertonic en {carpeta:?}");

    let base = std::env::temp_dir().join(format!("weddell muestras ñ {}", std::process::id()));
    let rutas = Rutas::nuevas(base.clone());
    rutas.crear().unwrap();
    let programa = env!("CARGO_BIN_EXE_motor-falso").into();
    let motor = voz::MotorVoz::nuevo(programa, vec![voz::MARCA.into()]);
    let pedir = |idioma: &str, sid: u32| voz::Pedido {
        modelo: carpeta.clone(),
        idioma: idioma.into(),
        sid,
        velocidad: 1.0,
        pasos: 8,
        grupos: vec![voz::Grupo {
            partes: vec![muestra::frase(idioma).unwrap().into()],
            salida: base.join(format!("{idioma}-{sid}.wav")),
        }],
    };
    let ctx = Contexto::suelto();
    let pedidos = (0..voz::VOCES)
        .map(|sid| pedir("es", sid))
        .chain(modelo.idiomas.iter().map(|i| pedir(i, 0)));
    let mut mal = Vec::new();
    for p in pedidos {
        motor.sintetizar(&p, &rutas, &ctx, &mut |_, _| {}).await.unwrap();
        let (muestras, frecuencia) = leer_wav(&p.grupos[0].salida).unwrap();
        let dura = muestras.len() as f32 / frecuencia as f32;
        println!("{} sid-{}: {dura:.1} s", p.idioma, p.sid);
        if p.idioma != "es" {
            continue;
        }
        let hz = tono_medio(&muestras, frecuencia);
        println!("  tono: {hz:.0} Hz");
        // Cada toma varía: las femeninas miden de 160 a 210 Hz; las masculinas,
        // de 90 a 150.
        if (hz > 155.0) != (p.sid < 5) {
            mal.push(p.sid);
        }
    }
    motor.cerrar();
    let _ = std::fs::remove_dir_all(base);
    assert!(mal.is_empty(), "el tono no cuadra en estas voces: {mal:?}");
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
