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

/// Las voces de Pocket con el programa y el modelo de verdad, desde una carpeta
/// de datos temporal (con espacios y tildes) que se llena con lo ya bajado:
/// `WEDDELL_POCKET` (con `bin/<paquete>/` y `es/`) y, para mezclar, la carpeta
/// descomprimida de Supertonic en `WEDDELL_SUPERTONIC`.
#[tokio::test]
#[ignore = "necesita Pocket TTS y Supertonic ya bajados, y ffmpeg"]
async fn voces_pocket_reales() {
    use std::path::{Path, PathBuf};
    use weddell_nucleo::catalogo::Aceleracion;
    use weddell_nucleo::descargas::carpeta_de_paquete;
    use weddell_nucleo::proyectos;
    use weddell_nucleo::tareas::proyecto;

    let origen = PathBuf::from(std::env::var_os("WEDDELL_POCKET").expect("falta WEDDELL_POCKET"));
    let supertonic =
        PathBuf::from(std::env::var_os("WEDDELL_SUPERTONIC").expect("falta WEDDELL_SUPERTONIC"));
    let base = std::env::temp_dir().join(format!("weddell José Ñ real {}", std::process::id()));
    let rutas = Rutas::nuevas(base.clone());
    rutas.crear().unwrap();
    let poner = |desde: &Path, hacia: &Path| {
        std::fs::create_dir_all(hacia.parent().unwrap()).unwrap();
        if std::fs::hard_link(desde, hacia).is_err() {
            std::fs::copy(desde, hacia).unwrap();
        }
    };
    let catalogo = Catalogo::incluido().unwrap();
    let motor = rutas.motor("pocket", Aceleracion::Cpu);
    for paquete in std::fs::read_dir(origen.join("bin")).unwrap().flatten() {
        for f in std::fs::read_dir(paquete.path()).unwrap().flatten() {
            poner(&f.path(), &motor.join(paquete.file_name()).join(f.file_name()));
        }
    }
    std::fs::write(motor.join(".listo"), &catalogo.motor("pocket").unwrap().version).unwrap();
    for a in &catalogo.modelo("pocket-es").unwrap().archivos {
        let nombre = a.destino.rsplit('/').next().unwrap();
        poner(&origen.join("es").join(nombre), &rutas.archivo_modelo(a));
    }
    let paquete = rutas.archivo_modelo(&catalogo.modelo("supertonic-3").unwrap().archivos[0]);
    let carpeta = carpeta_de_paquete(&paquete);
    let dentro = carpeta.join(supertonic.file_name().unwrap());
    for f in std::fs::read_dir(&supertonic).unwrap().flatten() {
        if f.path().is_file() {
            poner(&f.path(), &dentro.join(f.file_name()));
        }
    }
    std::fs::write(carpeta.join(".listo"), "").unwrap();

    let programa = env!("CARGO_BIN_EXE_motor-falso").into();
    let env = Entorno {
        equipo: equipo::detectar(rutas.base()),
        rutas,
        catalogo,
        elegidos: Default::default(),
        voz: voz::MotorVoz::nuevo(programa, vec![voz::MARCA.into()]),
        nube: weddell_nucleo::nube::Nube::nueva(""),
    };
    let texto = "Había una vez un faro junto al mar. Cada noche, su luz guiaba a los barcos.";
    for velocidad in [1.0, 1.5] {
        let p = voz::Peticion {
            texto: texto.into(),
            idioma: Some("es".into()),
            voz: Some("pocket-lola".into()),
            velocidad: Some(velocidad),
            modelo_id: None,
        };
        let inicio = std::time::Instant::now();
        let r = voz::hablar(env.clone(), p, Contexto::suelto()).await.unwrap();
        let proceso = inicio.elapsed().as_secs_f32();
        let (muestras, f) = leer_wav(&r.archivos[0]).unwrap();
        let potencia = (muestras.iter().map(|x| x * x).sum::<f32>() / muestras.len() as f32).sqrt();
        println!(
            "pocket-lola x{velocidad}: {:.2} s de audio en {proceso:.2} s, {f} Hz, rms {potencia:.3}, tono {:.0} Hz",
            muestras.len() as f32 / f as f32,
            tono_medio(&muestras, f)
        );
        assert!(f == 24_000 && potencia > 0.01);
    }
    // Un texto que empieza por guion y otro largo, en varios trozos.
    for texto in ["-¿Vienes? -dijo ella.".to_string(), texto.repeat(10)] {
        let p = voz::Peticion {
            texto: texto.clone(),
            idioma: Some("es".into()),
            voz: Some("pocket-bill_boerst".into()),
            velocidad: None,
            modelo_id: None,
        };
        let inicio = std::time::Instant::now();
        let r = voz::hablar(env.clone(), p, Contexto::suelto()).await.unwrap();
        let proceso = inicio.elapsed().as_secs_f32();
        let (muestras, f) = leer_wav(&r.archivos[0]).unwrap();
        println!(
            "pocket-bill_boerst, {} letras: {:.2} s de audio en {proceso:.2} s",
            texto.chars().count(),
            muestras.len() as f32 / f as f32
        );
    }

    let nuevo = proyectos::Nuevo {
        nombre: "Prueba mixta".into(),
        idioma: "es".into(),
        voz: "pocket-lola".into(),
        velocidad: None,
        texto: "El primer párrafo lo dice Lola.\n\nEl segundo, una voz de antes.".into(),
    };
    let p = proyectos::crear(&env.rutas, nuevo).unwrap();
    let cambios = proyectos::Cambios {
        id: p.id.clone(),
        nombre: p.nombre.clone(),
        idioma: p.idioma.clone(),
        pausa: p.pausa,
        parrafos: p
            .parrafos
            .iter()
            .zip(["pocket-lola", "sid-6"])
            .map(|(x, voz)| proyectos::CambioParrafo {
                id: x.id.clone(),
                texto: x.texto.clone(),
                voz: voz.into(),
                velocidad: 1.2,
            })
            .collect(),
    };
    proyectos::guardar(&env.rutas, cambios).unwrap();
    let inicio = std::time::Instant::now();
    let ocupado = proyectos::ocupar(&env.rutas, &p.id).unwrap();
    proyecto::generar(env.clone(), ocupado, None, Contexto::suelto())
        .await
        .unwrap();
    let ocupado = proyectos::ocupar(&env.rutas, &p.id).unwrap();
    let r = proyecto::exportar(env.clone(), ocupado, "wav".into(), Contexto::suelto())
        .await
        .unwrap();
    let (muestras, f) = leer_wav(&r.archivos[0]).unwrap();
    println!(
        "proyecto mixto: {:.2} s de audio a {f} Hz en {:.2} s",
        muestras.len() as f32 / f as f32,
        inicio.elapsed().as_secs_f32()
    );
    env.voz.cerrar();
    match std::env::var_os("WEDDELL_CONSERVAR") {
        Some(_) => println!("quedó en {}", base.display()),
        None => std::fs::remove_dir_all(base).unwrap(),
    }
}
