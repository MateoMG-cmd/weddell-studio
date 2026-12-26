//! Los trabajos de punta a punta con motores de mentira.

use std::path::PathBuf;

use serde_json::json;
use weddell_nucleo::catalogo::{Apartado, Catalogo};
use weddell_nucleo::equipo;
use weddell_nucleo::historial;
use weddell_nucleo::motores::ffmpeg_del_sistema;
use weddell_nucleo::proyectos::{self, EstadoParrafo, Proyecto};
use weddell_nucleo::rutas::Rutas;
use weddell_nucleo::tareas::muestra::{muestra, PeticionMuestra};
use weddell_nucleo::tareas::{
    clonar, doblar, imagen, proyecto, traducir, transcribir, video, voz, Entorno,
};
use weddell_nucleo::trabajos::{Contexto, EstadoTrabajo, TipoTrabajo, Trabajos};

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

    // Cada audio deja su historial; el que falló, no.
    let lista = historial::listar(&env.rutas).unwrap();
    assert_eq!(lista.len(), 2);
    let primero = lista.iter().find(|a| a.ruta == r.archivos[0]).unwrap();
    assert_eq!(primero.texto.as_deref(), Some("Hola, ¿qué tal?"));
    assert_eq!(primero.voz.as_deref(), Some("sid-0"));
    assert_eq!(primero.voz_nombre.as_deref(), Some("Voz 1"));
    assert_eq!(primero.idioma.as_deref(), Some("es"));
    assert_eq!(primero.velocidad, Some(1.0));
    assert_eq!(primero.modelo_id.as_deref(), Some("voz"));
}

fn pedir_muestra(voz: &str, idioma: Option<&str>) -> PeticionMuestra {
    PeticionMuestra {
        voz: voz.into(),
        idioma: idioma.map(Into::into),
        modelo_id: None,
    }
}

#[tokio::test]
async fn muestra_de_cada_voz_una_sola_vez() {
    let env = entorno("muestra");
    let r = muestra(&env, pedir_muestra("sid-3", None)).await.unwrap();
    assert_eq!(r, env.rutas.base().join("muestras").join("voz-sid-3-es.wav"));
    assert!(std::fs::metadata(&r).unwrap().len() > 44);
    // La segunda vez no se regenera: queda lo que haya en disco.
    std::fs::write(&r, b"la de antes").unwrap();
    assert_eq!(muestra(&env, pedir_muestra("sid-3", Some(""))).await.unwrap(), r);
    assert_eq!(std::fs::read(&r).unwrap(), b"la de antes");
    for mala in ["../x", "sid-10", "sid-3/../x", "v123"] {
        assert!(muestra(&env, pedir_muestra(mala, None)).await.is_err(), "{mala}");
    }
    // El modelo de mentira solo habla es y en.
    for idioma in ["fr", "../x"] {
        let e = muestra(&env, pedir_muestra("sid-0", Some(idioma))).await.unwrap_err();
        assert!(e.to_string().contains("idioma"), "{e}");
    }
    env.voz.cerrar();
}

#[tokio::test]
async fn guardar_mp3_junto_al_wav() {
    con_ffmpeg!();
    let env = entorno("mp3");
    let wav = env.rutas.salida("voz").join("canción de año.wav");
    weddell_nucleo::medios::escribir_wav(&wav, &vec![0.1; 24000], 24000).unwrap();
    let ctx = Contexto::suelto();
    let mp3 = historial::guardar_mp3(&env, &wav, &ctx).await.unwrap();
    assert_eq!(mp3, wav.with_extension("mp3"));
    assert!(std::fs::metadata(&mp3).unwrap().len() > 0);
    let info = std::process::Command::new(ffmpeg_del_sistema().unwrap())
        .args(["-hide_banner", "-i"])
        .arg(&mp3)
        .output()
        .unwrap();
    let info = String::from_utf8_lossy(&info.stderr).into_owned();
    assert!(info.contains("mp3") && info.contains("192 kb/s"), "{info}");
    // Si ya existe no se rehace.
    std::fs::write(&mp3, b"el de antes").unwrap();
    assert_eq!(historial::guardar_mp3(&env, &wav, &ctx).await.unwrap(), mp3);
    assert_eq!(std::fs::read(&mp3).unwrap(), b"el de antes");
    assert_eq!(historial::listar(&env.rutas).unwrap()[0].mp3, Some(mp3.clone()));

    let fuera = audio(&env, "fuera.wav", 1);
    assert!(historial::guardar_mp3(&env, &fuera, &ctx).await.is_err());
    assert!(!fuera.with_extension("mp3").exists());
    assert!(historial::guardar_mp3(&env, &mp3, &ctx).await.is_err());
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
    let lista = historial::listar(&env.rutas).unwrap();
    assert_eq!(lista[0].texto.as_deref(), Some("Canción en español"));
    assert_eq!(lista[0].voz.as_deref(), Some(id.as_str()));
    assert_eq!(lista[0].voz_nombre.as_deref(), Some("Mi voz"));
    // El pedido traía el modelo de voz; queda anotado el que clonó.
    assert_eq!(lista[0].modelo_id.as_deref(), Some("clon"));
    // La muestra de una voz clonada es su audio de referencia.
    assert_eq!(muestra(&env, pedir_muestra(&id, Some("fr"))).await.unwrap(), guardada);
    assert!(clonar::voces(&env).iter().all(|v| v.tono.is_some() == (v.origen == "modelo")));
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

fn nuevo_proyecto(env: &Entorno, texto: &str) -> Proyecto {
    let n = proyectos::Nuevo {
        nombre: "Mi cuento: parte 1".into(),
        idioma: "es".into(),
        voz: "sid-0".into(),
        velocidad: None,
        texto: texto.into(),
    };
    proyectos::crear(&env.rutas, n).unwrap()
}

fn guardar_proyecto(env: &Entorno, p: &Proyecto) -> Proyecto {
    let c = proyectos::Cambios {
        id: p.id.clone(),
        nombre: p.nombre.clone(),
        idioma: p.idioma.clone(),
        pausa: p.pausa,
        parrafos: p
            .parrafos
            .iter()
            .map(|x| proyectos::CambioParrafo {
                id: x.id.clone(),
                texto: x.texto.clone(),
                voz: x.voz.clone(),
                velocidad: x.velocidad,
            })
            .collect(),
    };
    proyectos::guardar(&env.rutas, c).unwrap()
}

async fn generar(env: &Entorno, id: &str, pedidos: Option<&[&str]>) {
    let ocupado = proyectos::ocupar(&env.rutas, id).unwrap();
    let pedidos = pedidos.map(|ids| ids.iter().map(|i| i.to_string()).collect());
    let r = proyecto::generar(env.clone(), ocupado, pedidos, Contexto::suelto())
        .await
        .unwrap();
    assert_eq!(r.datos.unwrap()["proyecto"], id);
}

async fn exportar(env: &Entorno, id: &str, formato: &str) -> Result<PathBuf, String> {
    let ocupado = proyectos::ocupar(&env.rutas, id).unwrap();
    proyecto::exportar(env.clone(), ocupado, formato.into(), Contexto::suelto())
        .await
        .map(|r| r.archivos[0].clone())
        .map_err(|e| e.to_string())
}

fn audios(p: &Proyecto) -> Vec<Option<PathBuf>> {
    p.parrafos.iter().map(|x| x.audio.as_ref().map(|a| a.ruta.clone())).collect()
}

#[tokio::test]
async fn proyecto_entero_uno_solo_y_exportar() {
    let env = entorno("proyecto");
    let p = nuevo_proyecto(&env, "Uno.\n\nDos.\n\nTres.");
    let e = exportar(&env, &p.id, "wav").await.unwrap_err();
    assert_eq!(e, "Faltan 3 párrafos por generar.");

    generar(&env, &p.id, None).await;
    let mut p = proyectos::abrir(&env.rutas, &p.id).unwrap();
    assert!(p
        .parrafos
        .iter()
        .all(|x| proyectos::estado(x, "es") == EstadoParrafo::Listo));
    let a = p.parrafos[1].audio.as_ref().unwrap();
    assert_eq!((a.segundos, a.modelo_id.as_str(), a.texto.as_str()), (1.0, "voz", "Dos."));
    let antes = audios(&p);

    // Cambia uno: solo se rehace ese, y el anterior desaparece.
    p.parrafos[1].texto = "Dos, corregido.".into();
    guardar_proyecto(&env, &p);
    let e = exportar(&env, &p.id, "wav").await.unwrap_err();
    assert_eq!(e, "Falta 1 párrafo por generar.");
    generar(&env, &p.id, None).await;
    let q = proyectos::abrir(&env.rutas, &p.id).unwrap();
    let despues = audios(&q);
    assert_eq!((&despues[0], &despues[2]), (&antes[0], &antes[2]));
    assert_ne!(despues[1], antes[1]);
    assert!(!antes[1].as_ref().unwrap().exists());
    // Pedido por id, se regenera aunque esté listo.
    generar(&env, &p.id, Some(&["p3"])).await;
    let q = proyectos::abrir(&env.rutas, &p.id).unwrap();
    assert_eq!(audios(&q)[..2], despues[..2]);
    assert_ne!(audios(&q)[2], despues[2]);

    let wav = exportar(&env, &p.id, "wav").await.unwrap();
    let nombre = wav.file_name().unwrap().to_string_lossy().into_owned();
    assert!(nombre.starts_with("Mi cuento parte 1_") && nombre.ends_with(".wav"), "{nombre}");
    assert_eq!(wav.parent().unwrap(), env.rutas.salida("proyectos"));
    let (muestras, f) = weddell_nucleo::medios::leer_wav(&wav).unwrap();
    assert_eq!((muestras.len(), f), (3 * 44_100 + 2 * 26_460, 44_100));
    let lista = weddell_nucleo::archivos::listar(&env.rutas).unwrap();
    assert_eq!((lista.len(), lista[0].tipo.as_str()), (1, "proyectos"));
    assert!(historial::listar(&env.rutas).unwrap().is_empty());
    env.voz.cerrar();
}

#[tokio::test]
async fn cancelar_un_proyecto_conserva_lo_hecho() {
    let env = entorno("proyecto cancelado");
    let p = nuevo_proyecto(&env, "Uno.\n\nDos.\n\nTARDA.\n\nCuatro.");
    let trabajos = Trabajos::nuevo();
    let ocupado = proyectos::ocupar(&env.rutas, &p.id).unwrap();
    let para = env.clone();
    let id = trabajos.encolar(TipoTrabajo::Proyecto, "Cuento", None, move |ctx| {
        proyecto::generar(para, ocupado, None, ctx)
    });
    let hechos = || {
        let p = proyectos::abrir(&env.rutas, &p.id).unwrap();
        audios(&p).iter().flatten().count()
    };
    let esperar = || tokio::time::sleep(std::time::Duration::from_millis(20));
    for _ in 0..500 {
        if hechos() == 2 {
            break;
        }
        esperar().await;
    }
    assert_eq!(hechos(), 2);
    assert!(proyectos::ocupar(&env.rutas, &p.id).is_err());
    assert!(trabajos.cancelar(&id));
    for _ in 0..500 {
        if trabajos.obtener(&id).unwrap().estado.terminado() {
            break;
        }
        esperar().await;
    }
    assert_eq!(trabajos.obtener(&id).unwrap().estado, EstadoTrabajo::Cancelado);
    assert_eq!(hechos(), 2);
    proyectos::borrar(&env.rutas, &p.id).unwrap();
    env.voz.cerrar();
}

#[tokio::test]
async fn proyecto_con_voz_clonada() {
    con_ffmpeg!();
    let env = entorno("proyecto clonado");
    let pedido = clonar::PeticionVoz {
        nombre: "Mi voz".into(),
        audio: audio(&env, "muestra.wav", 6),
        texto_ref: "Esto es lo que digo.".into(),
        idioma: "es".into(),
        consentimiento: true,
    };
    let voz = clonar::guardar_voz(&env, pedido, &Contexto::suelto()).await.unwrap();
    let mut p = nuevo_proyecto(&env, "Uno.\n\nDos.\n\nTres.");
    p.parrafos[0].voz = voz.clone();
    p.parrafos[2].voz = voz.clone();
    let p = guardar_proyecto(&env, &p);
    generar(&env, &p.id, None).await;
    let q = proyectos::abrir(&env.rutas, &p.id).unwrap();
    let modelos: Vec<_> = q
        .parrafos
        .iter()
        .map(|x| x.audio.as_ref().unwrap().modelo_id.clone())
        .collect();
    assert_eq!(modelos, ["clon", "voz", "clon"]);

    // 24 000 y 44 100 Hz: se igualan a 44 100.
    let wav = exportar(&env, &p.id, "wav").await.unwrap();
    let nombre = wav.file_name().unwrap().to_string_lossy().into_owned();
    assert!(nombre.starts_with("voz-clonada-ia_Mi cuento parte 1_"), "{nombre}");
    let (muestras, f) = weddell_nucleo::medios::leer_wav(&wav).unwrap();
    assert_eq!(f, 44_100);
    let esperadas = 4410 + 44_100 + 4410 + 2 * 26_460;
    assert!(muestras.len().abs_diff(esperadas) < 100, "{}", muestras.len());
    let mp3 = exportar(&env, &p.id, "mp3").await.unwrap();
    assert!(mp3.extension().unwrap() == "mp3" && std::fs::metadata(&mp3).unwrap().len() > 0);

    // Una voz que ya no existe: dice qué párrafo es.
    clonar::borrar_voz(&env.rutas, &voz).unwrap();
    let ocupado = proyectos::ocupar(&env.rutas, &p.id).unwrap();
    let pedidos = Some(vec!["p3".to_string()]);
    let e = proyecto::generar(env.clone(), ocupado, pedidos, Contexto::suelto())
        .await
        .unwrap_err();
    assert_eq!(e.to_string(), "Párrafo 3: Esa voz ya no existe.");
    env.voz.cerrar();
}

/// Añade al entorno el motor de Pocket y las voces en español (Lola y Giovanni).
fn con_pocket(mut env: Entorno) -> Entorno {
    let programa = format!("motor-falso{}", std::env::consts::EXE_SUFFIX);
    let motor = json!({"id": "pocket", "nombre": "pocket", "version": "1", "licencia": "MIT",
        "variantes": [{"so": std::env::consts::OS, "arquitectura": std::env::consts::ARCH,
            "aceleracion": "cpu", "ejecutable": programa,
            "archivos": [{"url": "https://ejemplo.test/p.zip", "destino": "p.zip", "bytes": 1,
                "rol": "paquete"}]}]});
    let archivos: Vec<_> = [("modelo", "model"), ("tokenizador", "tokenizer"), ("voz", "lola"), ("voz", "giovanni")]
        .map(|(rol, n)| {
            json!({"url": "https://ejemplo.test/a", "destino": format!("pocket/es/{n}.safetensors"),
                "bytes": 3, "rol": rol})
        })
        .into();
    let modelo = json!({"id": "pocket-es", "apartado": "voz", "nombre": "Voces en español",
        "resumen": "", "motor": "pocket", "archivos": archivos, "licencia": "MIT",
        "comercial": true, "idiomas": ["es"], "calidad": 5, "velocidad": 5, "vram_min_gb": 0,
        "vram_ideal_gb": 0, "ram_min_gb": 0, "cpu": "bien", "aceleraciones": []});
    env.catalogo.motores.push(serde_json::from_value(motor).unwrap());
    env.catalogo.modelos.push(serde_json::from_value(modelo).unwrap());
    let carpeta = env.rutas.motor("pocket", weddell_nucleo::catalogo::Aceleracion::Cpu);
    std::fs::create_dir_all(carpeta.join("paquete ñ")).unwrap();
    let destino = carpeta.join("paquete ñ").join(&programa);
    if std::fs::hard_link(FALSO, &destino).is_err() {
        std::fs::copy(FALSO, &destino).unwrap();
    }
    std::fs::write(carpeta.join(".listo"), "1").unwrap();
    std::fs::create_dir_all(voces_pocket(&env)).unwrap();
    for n in ["model", "tokenizer", "lola", "giovanni"] {
        std::fs::write(voces_pocket(&env).join(format!("{n}.safetensors")), "abc").unwrap();
    }
    env
}

fn voces_pocket(env: &Entorno) -> PathBuf {
    env.rutas.modelos().join("pocket").join("es")
}

fn pedir_voz(texto: &str, voz: Option<&str>, idioma: &str) -> voz::Peticion {
    voz::Peticion {
        texto: texto.into(),
        idioma: Some(idioma.into()),
        voz: voz.map(Into::into),
        velocidad: None,
        modelo_id: None,
    }
}

async fn decir(env: &Entorno, p: voz::Peticion) -> Result<PathBuf, String> {
    voz::hablar(env.clone(), p, Contexto::suelto())
        .await
        .map(|r| {
            assert!(r.datos.is_none(), "un audio de Pocket o Supertonic no lleva marca");
            r.archivos[0].clone()
        })
        .map_err(|e| e.to_string())
}

fn medir(ruta: &std::path::Path) -> (usize, u32) {
    let (muestras, f) = weddell_nucleo::medios::leer_wav(ruta).unwrap();
    (muestras.len(), f)
}

#[tokio::test]
async fn pocket_habla_en_rutas_con_espacios_y_tildes() {
    let env = con_pocket(entorno("pocket José Núñez"));
    let texto = "-Hola, ¿qué tal? Canción.";
    let letras = texto.chars().count();
    let mut p = pedir_voz(texto, Some("pocket-lola"), "es");
    // El modelo pedido no cuenta en las voces de Pocket.
    p.modelo_id = Some("voz".into());
    let r = decir(&env, p).await.unwrap();
    assert_eq!(medir(&r), (letras * 1200, 24_000));
    let nombre = r.file_name().unwrap().to_string_lossy().into_owned();
    assert!(nombre.starts_with("voz_"), "{nombre}");
    let anotado = &historial::listar(&env.rutas).unwrap()[0];
    assert_eq!(anotado.voz.as_deref(), Some("pocket-lola"));
    assert_eq!(anotado.voz_nombre.as_deref(), Some("Lola"));
    assert_eq!(anotado.modelo_id.as_deref(), Some("pocket-es"));
    let dichos = || std::fs::read_to_string(voces_pocket(&env).join("textos.txt")).unwrap();
    assert_eq!(dichos().lines().next(), Some(texto));

    // La velocidad cambia la duración; sin voz elegida habla Lola.
    let mut p = pedir_voz(texto, None, "es");
    p.velocidad = Some(1.5);
    let r = decir(&env, p).await.unwrap();
    assert_eq!(medir(&r).0, (letras as f64 * 1200.0 / 1.5).round() as usize);
    let lista = historial::listar(&env.rutas).unwrap();
    assert!(lista.iter().any(|a| a.ruta == r && a.voz.as_deref() == Some("pocket-lola") && a.velocidad == Some(1.5)));

    // Un texto largo va en trozos de hasta 600 letras, con una pausa entre ellos.
    let largo = "Una frase de prueba con su punto. ".repeat(40);
    let antes = dichos().lines().count();
    let r = decir(&env, pedir_voz(&largo, Some("pocket-giovanni"), "es")).await.unwrap();
    let trozos: Vec<usize> = dichos().lines().skip(antes).map(|l| l.chars().count()).collect();
    assert!(trozos.len() == 3 && trozos.iter().all(|&n| n <= 600), "{trozos:?}");
    assert_eq!(medir(&r).0, trozos.iter().sum::<usize>() * 1200 + 2 * 6000);

    let m = muestra(&env, pedir_muestra("pocket-lola", None)).await.unwrap();
    assert_eq!(m, env.rutas.base().join("muestras").join("pocket-es-pocket-lola-es.wav"));
    assert_eq!(medir(&m).1, 24_000);
    // No quedan restos.
    let temporal = env.rutas.base().join("temporal");
    assert_eq!(std::fs::read_dir(temporal).unwrap().count(), 0);
}

#[tokio::test]
async fn pocket_errores_ids_viejos_y_favoritas() {
    let env = con_pocket(entorno("pocket errores"));
    // Lo de antes sigue: Supertonic en español, pida el modelo que pida.
    let mut p = pedir_voz("Hola.", Some("sid-3"), "es");
    p.modelo_id = Some("pocket-es".into());
    let r = decir(&env, p).await.unwrap();
    assert_eq!(medir(&r).1, 44_100);
    assert_eq!(historial::listar(&env.rutas).unwrap()[0].modelo_id.as_deref(), Some("voz"));
    // Sin voz en un idioma que Pocket no tiene, la primera de Supertonic.
    decir(&env, pedir_voz("Hello.", None, "en")).await.unwrap();
    env.voz.cerrar();

    for (voz, idioma, espera) in [
        ("pocket-lola", "en", "Esa voz no habla ese idioma. Elige otro."),
        ("pocket-lola", "../x", "Esa voz no habla ese idioma. Elige otro."),
        ("pocket-javert", "es", "Esa voz ya no existe."),
        // Está en la lista, pero este modelo no la trae.
        ("pocket-estelle", "es", "Esa voz no habla ese idioma. Elige otro."),
        ("sid-3", "fr", "Esa voz no habla ese idioma. Elige otro."),
    ] {
        let e = decir(&env, pedir_voz("Hola.", Some(voz), idioma)).await.unwrap_err();
        assert_eq!(e, espera, "{voz} {idioma}");
        assert!(muestra(&env, pedir_muestra(voz, Some(idioma))).await.is_err(), "{voz}");
    }

    let voces = clonar::voces(&env);
    let ids: Vec<&str> = voces.iter().map(|v| v.id.as_str()).collect();
    assert_eq!(ids[..3], ["pocket-lola", "pocket-giovanni", "sid-0"]);
    assert_eq!(voces.len(), 12);
    assert_eq!(voces[0].modelos.get("es").map(String::as_str), Some("pocket-es"));
    assert_eq!(voces[0].modelo_id.as_deref(), Some("pocket-es"));
    assert_eq!((voces[0].tono, voces[0].origen), (Some("femenina"), "modelo"));
    // Supertonic ya no ofrece lo que tiene Pocket.
    assert_eq!(voces[2].modelos.keys().collect::<Vec<_>>(), ["en"]);
    assert_eq!(voces[2].modelo_id.as_deref(), Some("voz"));
    let mut favoritas = ["pocket-giovanni", "pocket-javert", "v999", "sid-3", ""]
        .map(String::from)
        .to_vec();
    clonar::quitar_perdidas(&env, &mut favoritas);
    assert_eq!(favoritas, ["pocket-giovanni", "sid-3"]);

    // Falta el archivo de una voz.
    std::fs::remove_file(voces_pocket(&env).join("lola.safetensors")).unwrap();
    for voz in [Some("pocket-lola"), None] {
        let e = decir(&env, pedir_voz("Hola.", voz, "es")).await.unwrap_err();
        assert_eq!(e, "Falta descargar las voces en español.");
    }
    let e = muestra(&env, pedir_muestra("pocket-lola", None)).await.unwrap_err();
    assert_eq!(e.to_string(), "Falta descargar las voces en español.");
    // Falta Supertonic.
    let paquete = env.rutas.archivo_modelo(&env.catalogo.modelo("voz").unwrap().archivos[0]);
    let carpeta = weddell_nucleo::descargas::carpeta_de_paquete(&paquete);
    std::fs::remove_file(carpeta.join(".listo")).unwrap();
    let e = decir(&env, pedir_voz("Hola.", Some("sid-3"), "es")).await.unwrap_err();
    assert_eq!(e, "Falta descargar Supertonic 3, que es la IA de esa voz.");
    let e = decir(&env, pedir_voz("Hello.", Some("sid-3"), "en")).await.unwrap_err();
    assert_eq!(e, "Falta descargar las voces en inglés.");
    // Un fallo del programa se explica y queda en el registro.
    std::fs::write(voces_pocket(&env).join("lola.safetensors"), "abc").unwrap();
    let e = decir(&env, pedir_voz("REVIENTA", None, "es")).await.unwrap_err();
    assert!(e.starts_with("El motor de voz falló."), "{e}");
    assert!(std::fs::read_to_string(env.rutas.registro()).unwrap().contains("El motor de voz"));
}

#[tokio::test]
async fn cancelar_mata_el_proceso_de_pocket() {
    let env = con_pocket(entorno("pocket cancelar"));
    let trabajos = Trabajos::nuevo();
    let para = env.clone();
    let id = trabajos.encolar(TipoTrabajo::Voz, "Voz", None, move |ctx| {
        voz::hablar(para, pedir_voz("TARDA.", Some("pocket-lola"), "es"), ctx)
    });
    let latido = voces_pocket(&env).join("latido.txt");
    let largo = || std::fs::metadata(&latido).map_or(0, |m| m.len());
    let esperar = |ms| tokio::time::sleep(std::time::Duration::from_millis(ms));
    for _ in 0..500 {
        if largo() > 0 {
            break;
        }
        esperar(20).await;
    }
    assert!(largo() > 0);
    assert!(trabajos.cancelar(&id));
    for _ in 0..500 {
        if trabajos.obtener(&id).unwrap().estado.terminado() {
            break;
        }
        esperar(20).await;
    }
    assert_eq!(trabajos.obtener(&id).unwrap().estado, EstadoTrabajo::Cancelado);
    esperar(200).await;
    let antes = largo();
    esperar(500).await;
    assert_eq!(largo(), antes, "el proceso sigue vivo");
    assert!(historial::listar(&env.rutas).unwrap().is_empty());
}

#[tokio::test]
async fn proyecto_mezcla_pocket_supertonic_y_clonada() {
    let env = con_pocket(entorno("pocket proyecto"));
    let pedido = clonar::PeticionVoz {
        nombre: "Mi voz".into(),
        audio: audio(&env, "muestra.wav", 6),
        texto_ref: "Esto es lo que digo.".into(),
        idioma: "es".into(),
        consentimiento: true,
    };
    let clonada = clonar::guardar_voz(&env, pedido, &Contexto::suelto()).await.unwrap();
    let mut p = nuevo_proyecto(&env, "Uno.\n\nDos.\n\nTres.\n\nCuatro.");
    p.parrafos[0].voz = "pocket-lola".into();
    p.parrafos[2].voz = clonada;
    // Con guion bajo, como `pocket-bill_boerst`; vacía es Lola.
    p.parrafos[3].voz = String::new();
    p.parrafos[3].velocidad = 0.8;
    let p = guardar_proyecto(&env, &p);
    generar(&env, &p.id, None).await;
    let q = proyectos::abrir(&env.rutas, &p.id).unwrap();
    let modelos: Vec<_> = q
        .parrafos
        .iter()
        .map(|x| x.audio.as_ref().unwrap().modelo_id.clone())
        .collect();
    assert_eq!(modelos, ["pocket-es", "voz", "clon", "pocket-es"]);
    let segundos = q.parrafos[3].audio.as_ref().unwrap().segundos;
    assert!((segundos - 7.0 * 0.05 / 0.8).abs() < 0.01, "{segundos}");
    assert!(q.parrafos.iter().all(|x| proyectos::estado(x, "es") == EstadoParrafo::Listo));
    let mut con_bill = q.clone();
    con_bill.parrafos[0].voz = "pocket-bill_boerst".into();
    guardar_proyecto(&env, &con_bill);
    guardar_proyecto(&env, &q);

    // 24 000 y 44 100 Hz se igualan a 44 100.
    let wav = exportar(&env, &p.id, "wav").await.unwrap();
    let (muestras, f) = medir(&wav);
    assert_eq!(f, 44_100);
    let esperadas = 4 * 1200 * 44_100 / 24_000 + 44_100 + 4410 + 19_294 + 3 * 26_460;
    assert!(muestras.abs_diff(esperadas) < 200, "{muestras} {esperadas}");

    // Sin la clonada, el audio no lleva su marca.
    let mut sin = q.clone();
    sin.parrafos.remove(2);
    guardar_proyecto(&env, &sin);
    let wav = exportar(&env, &p.id, "wav").await.unwrap();
    let nombre = wav.file_name().unwrap().to_string_lossy().into_owned();
    assert!(nombre.starts_with("Mi cuento parte 1_"), "{nombre}");
    env.voz.cerrar();
}

#[tokio::test]
async fn doblar_con_una_voz_de_pocket() {
    con_ffmpeg!();
    let env = con_pocket(entorno("pocket doblar"));
    let video = env.rutas.base().join("mi video ñ.mp4");
    let estado = std::process::Command::new(ffmpeg_del_sistema().unwrap())
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i"])
        .arg("testsrc=size=64x64:rate=5:duration=3")
        .args(["-f", "lavfi", "-i", "sine=duration=3", "-shortest"])
        .arg(&video)
        .status()
        .unwrap();
    assert!(estado.success());
    let p = doblar::Peticion {
        video,
        idioma: "es".into(),
        voz: Some("pocket-giovanni".into()),
        conservar_fondo: false,
        modelo_id: None,
    };
    let r = doblar::doblar(env.clone(), p, Contexto::suelto()).await.unwrap();
    assert!(r.datos.is_none());
    let nombre = r.archivos[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(nombre.starts_with("doblaje_es"), "{nombre}");
    let dichos = std::fs::read_to_string(voces_pocket(&env).join("textos.txt")).unwrap();
    assert_eq!(dichos, "Buenos días.\n¿Qué tal?\n");
}
