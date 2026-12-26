//! Motor de mentira para las pruebas: según los argumentos imita a
//! whisper-cli, llama-server, crispasr, sd-cli o al proceso de voz.

use std::io::{BufRead, Read, Write};
use std::net::TcpListener;
use std::path::Path;

use weddell_nucleo::medios::escribir_wav;
use weddell_nucleo::tareas::voz::{servir, MARCA};

fn valor<'a>(args: &'a [String], nombre: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| a == nombre)?;
    args.get(i + 1).map(String::as_str)
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Como whisper-cli: un solo argumento `@archivo` trae los demás, uno por línea.
    if let [uno] = args.as_slice() {
        if let Some(archivo) = uno.strip_prefix('@') {
            let texto = std::fs::read_to_string(archivo).unwrap();
            args = texto.lines().map(String::from).collect();
        }
    }
    let tiene = |n: &str| args.iter().any(|a| a == n);
    if tiene(MARCA) {
        // El motor de voz de verdad, para las pruebas con Supertonic.
        servir();
    } else if args.first().is_some_and(|a| a == "generate") {
        generar(&args);
    } else if tiene("--voz") {
        voz();
    } else if tiene("--server") {
        servidor(&args, true);
    } else if tiene("--host") {
        servidor(&args, false);
    } else if tiene("-oj") {
        transcribir(&args);
    } else if tiene("-M") {
        dibujar(&args);
    } else {
        eprintln!("motor falso: argumentos desconocidos {args:?}");
        std::process::exit(2);
    }
}

fn exigir(ruta: Option<&str>) {
    if !ruta.is_some_and(|r| r.is_ascii() && Path::new(r).is_file()) {
        eprintln!("motor falso: falta {ruta:?}");
        std::process::exit(3);
    }
}

fn transcribir(args: &[String]) {
    exigir(valor(args, "-m"));
    exigir(valor(args, "-f"));
    for p in [30, 100] {
        eprintln!("whisper_print_progress_callback: progress = {p:3}%");
    }
    let json = r#"{"result":{"language":"es"},"transcription":[
        {"offsets":{"from":0,"to":1000},"text":" Buenos días."},
        {"offsets":{"from":1500,"to":2500},"text":" ¿Qué tal?"}]}"#;
    let json = match valor(args, "--prompt") {
        Some(p) => json.replace("Buenos días", &format!("Buenos días, {p}")),
        None => json.to_string(),
    };
    std::fs::write(format!("{}.json", valor(args, "-of").unwrap()), json).unwrap();
}

fn dibujar(args: &[String]) {
    for rol in ["-m", "--diffusion-model"] {
        if let Some(r) = valor(args, rol) {
            exigir(Some(r));
        }
    }
    let pasos: u32 = valor(args, "--steps").unwrap().parse().unwrap();
    eprint!("\r  |====| 5/58 - 22.80MB/s\x1b[K");
    for p in 1..=pasos {
        eprint!("\r  |====| {p}/{pasos} - 0.01s/it\x1b[K");
    }
    eprint!("\r  |====| 9/9 - 10.46s/it\x1b[K\n");
    let salida = valor(args, "-o").unwrap();
    if valor(args, "-M") == Some("vid_gen") {
        let estado = std::process::Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i"])
            .arg("testsrc=size=128x64:rate=8:duration=1")
            .args(["-c:v", "mjpeg", salida])
            .status()
            .unwrap();
        assert!(estado.success());
    } else {
        std::fs::write(salida, b"\x89PNG de mentira").unwrap();
    }
}

/// HTTP mínimo: /health y la ruta del motor que se imita.
fn servidor(args: &[String], clonar: bool) {
    exigir(valor(args, "-m"));
    let clave = if clonar {
        exigir(valor(args, "--codec-model"));
        valor(args, "--api-keys").unwrap().to_string()
    } else {
        std::env::var("LLAMA_API_KEY").unwrap()
    };
    let escucha = TcpListener::bind(("127.0.0.1", valor(args, "--port").unwrap().parse().unwrap()));
    for conexion in escucha.unwrap().incoming() {
        let mut c = conexion.unwrap();
        let mut leido = Vec::new();
        let mut trozo = [0; 4096];
        let (cabeza, cuerpo) = loop {
            let n = c.read(&mut trozo).unwrap_or(0);
            if n == 0 {
                break (String::new(), Vec::new());
            }
            leido.extend_from_slice(&trozo[..n]);
            let Some(fin) = leido.windows(4).position(|v| v == b"\r\n\r\n") else {
                continue;
            };
            let cabeza = String::from_utf8_lossy(&leido[..fin]).to_lowercase();
            let largo: usize = cabeza
                .lines()
                .find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok())
                .unwrap_or(0);
            if leido.len() >= fin + 4 + largo {
                break (cabeza, leido[fin + 4..].to_vec());
            }
        };
        let autorizado = cabeza.contains(&format!("authorization: bearer {clave}"));
        let pedido: serde_json::Value = serde_json::from_slice(&cuerpo).unwrap_or_default();
        let (estado, respuesta) = if cabeza.starts_with("get /health") {
            (200, b"{}".to_vec())
        } else if !autorizado {
            (401, Vec::new())
        } else if clonar {
            std::fs::write("ultimo-pedido.json", &cuerpo).unwrap();
            let voz = pedido["voice"].as_str().unwrap_or_default();
            if pedido["consent_attestation"].as_str().unwrap_or_default().is_empty()
                || !Path::new(&format!("{voz}.wav")).is_file()
            {
                (400, Vec::new())
            } else {
                escribir_wav(Path::new("falso.wav"), &[0.25; 2400], 24000).unwrap();
                let wav = std::fs::read("falso.wav").unwrap();
                std::fs::remove_file("falso.wav").unwrap();
                (200, wav)
            }
        } else {
            let texto = pedido["messages"][0]["content"].as_str().unwrap_or_default();
            let original = texto.split_once('\n').map_or("", |(_, t)| t);
            let json = serde_json::json!({
                "choices": [{"message": {"content": format!("EN: {original}")}}]
            });
            (200, json.to_string().into_bytes())
        };
        let _ = write!(
            c,
            "HTTP/1.1 {estado} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            respuesta.len()
        );
        let _ = c.write_all(&respuesta);
    }
}

/// Como `pocket-tts generate`. Anota cada texto junto a la voz y genera un tono
/// de 24 000 Hz que dura 0,05 s por letra.
fn generar(args: &[String]) {
    let mal = |que: &str| -> ! {
        eprintln!("motor falso: {que} {args:?}");
        std::process::exit(3);
    };
    if !args.iter().any(|a| a == "--quantize") || std::env::var("HF_HUB_OFFLINE").as_deref() != Ok("1") {
        mal("sin --quantize o sin HF_HUB_OFFLINE");
    }
    let config = std::fs::read_to_string(valor(args, "--config").unwrap()).unwrap();
    for clave in ["weights_path: ", "tokenizer_path: "] {
        let ruta = config.lines().find_map(|l| l.trim().strip_prefix(clave));
        let ruta: String = serde_json::from_str(ruta.unwrap_or_default()).unwrap_or_default();
        if !Path::new(&ruta).is_file() {
            mal("la configuración señala un archivo que no está");
        }
    }
    let voz = Path::new(valor(args, "--voice").unwrap());
    if !voz.is_file() || voz.extension().is_none_or(|e| e != "safetensors") {
        mal("falta la voz");
    }
    let Some(texto) = args.iter().find_map(|a| a.strip_prefix("--text=")) else {
        mal("sin texto");
    };
    let nota = |nombre: &str| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(voz.with_file_name(nombre))
            .unwrap()
    };
    writeln!(nota("textos.txt"), "{texto}").unwrap();
    if texto.contains("REVIENTA") {
        std::process::exit(1);
    }
    if texto.contains("TARDA") {
        // Da señales de vida hasta que lo matan.
        for _ in 0..1500 {
            write!(nota("latido.txt"), ".").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    let muestras: Vec<f32> = (0..texto.chars().count() * 1200)
        .map(|i| 0.3 * (std::f32::consts::TAU * 200.0 * i as f32 / 24_000.0).sin())
        .collect();
    escribir_wav(Path::new(valor(args, "--output-path").unwrap()), &muestras, 24_000).unwrap();
}

fn voz() {
    for linea in std::io::stdin().lock().lines() {
        let Ok(linea) = linea else { break };
        let p: serde_json::Value = serde_json::from_str(&linea).unwrap();
        for grupo in p["grupos"].as_array().unwrap() {
            if grupo["partes"].to_string().contains("REVIENTA") {
                std::process::exit(1);
            }
            // Da tiempo a cancelar a mitad.
            if grupo["partes"].to_string().contains("TARDA") {
                std::thread::sleep(std::time::Duration::from_secs(30));
            }
            println!(r#"{{"progreso":0,"total":1}}"#);
            let salida = grupo["salida"].as_str().unwrap();
            escribir_wav(Path::new(salida), &[0.1; 44100], 44100).unwrap();
        }
        println!(r#"{{"ok":true}}"#);
    }
}
