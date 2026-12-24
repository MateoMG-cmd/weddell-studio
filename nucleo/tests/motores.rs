//! Los trabajos de punta a punta con motores de mentira.

use std::path::PathBuf;

use serde_json::json;
use weddell_nucleo::catalogo::{Apartado, Catalogo};
use weddell_nucleo::equipo;
use weddell_nucleo::motores::ffmpeg_del_sistema;
use weddell_nucleo::rutas::Rutas;
use weddell_nucleo::tareas::{clonar, doblar, imagen, traducir, transcribir, video, voz, Entorno};
use weddell_nucleo::trabajos::Contexto;

const FALSO: &str = env!("CARGO_BIN_EXE_motor-falso");

/// Carpeta con acentos, catálogo de mentira y todo "instalado".
fn entorno(nombre: &str) -> Entorno {
    let base = std::env::temp_dir().join(format!("weddell prueba ñ {nombre} {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let rutas = Rutas::nuevas(base.clone());
    rutas.crear().unwrap();
    let programa = format!("motor-falso{}", std::env::consts::EXE_SUFFIX);
    let so = std::env::consts::OS;
    let arq = std::env::consts::ARCH;
    let ids = ["sherpa", "whispercpp", "llamacpp", "crispasr", "sdcpp"];
    let motores: Vec<_> = ids
        .iter()
        .map(|id| {
            json!({"id": id, "nombre": id, "version": "1", "licencia": "MIT",
                "integrado": *id == "sherpa",
                "variantes": [{"so": so, "arquitectura": arq, "aceleracion": "cpu",
                    "ejecutable": programa,
                    "archivos": [{"url": "https://ejemplo.test/m.zip", "destino": "m.zip",
                        "bytes": 1, "rol": "paquete"}]}]})
        })
        .collect();
    let modelo = |id: &str, apartado: &str, motor: &str, roles: &[&str]| {
        let archivos: Vec<_> = roles
            .iter()
            .map(|rol| {
                let ext = if *rol == "paquete" { "tar.bz2" } else { "bin" };
                json!({"url": "https://ejemplo.test/a", "destino": format!("{id}/{rol}.{ext}"),
                    "bytes": 3, "rol": rol})
            })
            .collect();
        json!({"id": id, "apartado": apartado, "nombre": id, "resumen": "", "motor": motor,
            "archivos": archivos, "licencia": "MIT", "comercial": true,
            "idiomas": ["es", "en"], "calidad": 1, "velocidad": 1, "vram_min_gb": 0,
            "vram_ideal_gb": 0, "ram_min_gb": 0, "cpu": "bien", "aceleraciones": [],
            "opciones": {"pasos": 3, "fps": 8}})
    };
    let catalogo = json!({
        "motores": motores,
        "modelos": [
            modelo("voz", "voz", "sherpa", &["paquete"]),
            modelo("oido", "transcribir", "whispercpp", &["modelo"]),
            modelo("traductor", "traducir", "llamacpp", &["modelo"]),
            modelo("clon", "clonar", "crispasr", &["modelo", "vae"]),
            modelo("dibujo", "imagen", "sdcpp", &["modelo"]),
            modelo("cine", "video", "sdcpp", &["difusion"]),
        ]
    });
    let catalogo = Catalogo::desde_json(&catalogo.to_string()).unwrap();
    for id in &ids[1..] {
        let carpeta = rutas.motor(id, weddell_nucleo::catalogo::Aceleracion::Cpu);
        std::fs::create_dir_all(&carpeta).unwrap();
        // Enlazar en vez de copiar evita en Linux el «archivo en uso» al
        // ejecutar algo recién escrito.
        if std::fs::hard_link(FALSO, carpeta.join(&programa)).is_err() {
            std::fs::copy(FALSO, carpeta.join(&programa)).unwrap();
        }
        std::fs::write(carpeta.join(".listo"), "1").unwrap();
    }
    for m in &catalogo.modelos {
        for a in &m.archivos {
            let r = rutas.archivo_modelo(a);
            std::fs::create_dir_all(r.parent().unwrap()).unwrap();
            if a.rol == "paquete" {
                let c = weddell_nucleo::descargas::carpeta_de_paquete(&r);
                std::fs::create_dir_all(&c).unwrap();
                std::fs::write(c.join(".listo"), "").unwrap();
            } else {
                std::fs::write(r, "abc").unwrap();
            }
        }
    }
    Entorno {
        equipo: equipo::detectar(&base),
        rutas,
        catalogo,
        elegidos: Default::default(),
        voz: voz::MotorVoz::nuevo(PathBuf::from(FALSO), vec!["--voz".into()]),
        nube: weddell_nucleo::nube::Nube::nueva(""),
    }
}

fn audio(env: &Entorno, nombre: &str, segundos: usize) -> PathBuf {
    let r = env.rutas.base().join(nombre);
    weddell_nucleo::medios::escribir_wav(&r, &vec![0.1; 8000 * segundos], 8000).unwrap();
    r
}

macro_rules! con_ffmpeg {
    () => {
        if ffmpeg_del_sistema().is_none() {
            eprintln!("sin ffmpeg en el PATH: prueba omitida");
            return;
        }
    };
}

#[tokio::test]
async fn voz_en_un_proceso_hijo() {
    let env = entorno("voz");
    let pedir = |texto: &str| voz::Peticion {
        texto: texto.into(),
        idioma: Some("es".into()),
        voz: None,
        velocidad: None,
        modelo_id: None,
    };
    let r = voz::hablar(env.clone(), pedir("Hola, ¿qué tal?"), Contexto::suelto())
        .await
        .unwrap();
    assert!(r.archivos[0].is_file());
    // Si el hijo se cae, hay error claro y el siguiente pedido funciona.
    assert!(voz::hablar(env.clone(), pedir("REVIENTA"), Contexto::suelto())
        .await
        .is_err());
    voz::hablar(env.clone(), pedir("Otra vez"), Contexto::suelto())
        .await
        .unwrap();
    env.voz.cerrar();
}

#[tokio::test]
async fn transcribir_y_doblar() {
    con_ffmpeg!();
    let env = entorno("doblar");
    let video = env.rutas.base().join("mi video ñ.mp4");
    let estado = std::process::Command::new(ffmpeg_del_sistema().unwrap())
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i"])
        .arg("testsrc=size=64x64:rate=5:duration=3")
        .args(["-f", "lavfi", "-i", "sine=duration=3", "-shortest"])
        .arg(&video)
        .status()
        .unwrap();
    assert!(estado.success());

    let p = transcribir::Peticion {
        archivo: video.clone(),
        idioma: None,
        nombres: None,
        modelo_id: None,
    };
    let con_pista = transcribir::Peticion {
        nombres: Some("Yiyi y José Ñuñoa".into()),
        ..p.clone()
    };
    let r = transcribir::transcribir(env.clone(), con_pista, Contexto::suelto())
        .await
        .unwrap();
    assert_eq!(r.texto.as_deref(), Some("Buenos días, Yiyi y José Ñuñoa.\n¿Qué tal?"));
    let r = transcribir::transcribir(env.clone(), p, Contexto::suelto())
        .await
        .unwrap();
    assert_eq!(r.texto.as_deref(), Some("Buenos días.\n¿Qué tal?"));
    assert_eq!(r.datos.unwrap()["segmentos"][1]["inicio"], 1.5);
    assert!(r.archivos.iter().all(|a| a.is_file()));

    let p = doblar::Peticion {
        video,
        idioma: "en".into(),
        voz: None,
        conservar_fondo: true,
        modelo_id: None,
    };
    let r = doblar::doblar(env.clone(), p, Contexto::suelto())
        .await
        .unwrap();
    assert_eq!(r.texto.as_deref(), Some("EN: Buenos días.\nEN: ¿Qué tal?"));
    assert!(std::fs::metadata(&r.archivos[0]).unwrap().len() > 0);
    assert!(std::fs::read_to_string(&r.archivos[1]).unwrap().contains("EN: Buenos"));
}

#[tokio::test]
async fn traducir_con_el_servidor() {
    let env = entorno("traducir");
    let modelo = env.modelo(Apartado::Traducir, None).unwrap();
    let ctx = Contexto::suelto();
    let t = traducir::Traductor::arrancar(&env, modelo, &mut Vec::new(), &ctx)
        .await
        .unwrap();
    assert_eq!(t.traducir("Hola", "en", &ctx).await.unwrap(), "EN: Hola");
    t.cerrar().await;
}

#[tokio::test]
async fn clonar_guarda_el_permiso_y_marca_el_resultado() {
    con_ffmpeg!();
    let env = entorno("clonar");
    let pedir = |consentimiento| clonar::PeticionVoz {
        nombre: "Mi voz".into(),
        audio: audio(&env, "muestra ñ.wav", 6),
        texto_ref: "Esto es lo que digo.".into(),
        idioma: "es".into(),
        consentimiento,
    };
    let ctx = Contexto::suelto();
    assert!(clonar::guardar_voz(&env, pedir(false), &ctx).await.is_err());
    let id = clonar::guardar_voz(&env, pedir(true), &ctx).await.unwrap();
    let guardada = env.rutas.voces().join(format!("{id}.wav"));
    let (_, frecuencia) = weddell_nucleo::medios::leer_wav(&guardada).unwrap();
    assert_eq!(frecuencia, 24000);
    assert!(clonar::voces(&env).iter().any(|v| v.origen == "clonada"));

    let p = voz::Peticion {
        texto: "Canción en español".into(),
        idioma: Some("es".into()),
        voz: Some(id.clone()),
        velocidad: None,
        modelo_id: Some("voz".into()),
    };
    let r = voz::hablar(env.clone(), p, Contexto::suelto()).await.unwrap();
    let nombre = r.archivos[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(nombre.starts_with(clonar::PREFIJO), "{nombre}");
    assert_eq!(r.datos.unwrap()["clonada"], true);
    let pedido = std::fs::read_to_string(env.rutas.voces().join("ultimo-pedido.json")).unwrap();
    assert!(pedido.contains("Canción en español") && pedido.contains("consent_attestation"));
    assert!(!pedido.contains("spoken_disclaimer"));
    clonar::borrar_voz(&env.rutas, &id).unwrap();
}

#[tokio::test]
async fn imagen_y_video() {
    let env = entorno("imagen");
    let p = imagen::Peticion {
        texto: "un faro, mañana".into(),
        estilo: "Cine".into(),
        ancho: 1024,
        alto: 1024,
        pasos: None,
        semilla: Some(7),
        donde: Some("pc".into()),
        modelo_id: None,
    };
    let r = imagen::crear(env.clone(), p, Contexto::suelto()).await.unwrap();
    assert!(r.archivos[0].is_file());
    con_ffmpeg!();
    let p = video::Peticion {
        imagen: None,
        texto: "olas".into(),
        segundos: 2.0,
        donde: Some("auto".into()),
        modelo_id: None,
    };
    let r = video::crear(env, p, Contexto::suelto()).await.unwrap();
    assert!(r.archivos[0].extension().unwrap() == "mp4" && r.archivos[0].is_file());
}
