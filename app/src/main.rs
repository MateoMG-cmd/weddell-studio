// Sin consola en la versión final.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod comandos;

use tauri::{Emitter, Manager, RunEvent};
use weddell_nucleo::tareas::voz;

fn main() {
    // Este mismo programa hace de motor de voz, en un proceso aparte.
    if std::env::args().any(|a| a == voz::MARCA) {
        voz::servir();
        return;
    }
    let app = tauri::Builder::default()
        // Va el primero: una segunda copia solo trae al frente la que ya está.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(ventana) = app.get_webview_window("main") {
                let _ = ventana.unminimize();
                let _ = ventana.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let estado = comandos::Estado::nuevo()?;
            // La interfaz solo puede leer la carpeta de datos (y lo que la
            // persona elija o arrastre, que Tauri añade solo).
            app.asset_protocol_scope()
                .allow_directory(estado.rutas.base(), true)?;
            let mut avisos = estado.trabajos.suscribir();
            app.manage(estado);
            let ventana = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                use tokio::sync::broadcast::error::RecvError;
                loop {
                    match avisos.recv().await {
                        Ok(trabajo) => {
                            let _ = ventana.emit("trabajo", trabajo);
                        }
                        Err(RecvError::Lagged(_)) => {}
                        Err(RecvError::Closed) => break,
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            comandos::equipo,
            comandos::biblioteca,
            comandos::descargar,
            comandos::pausar_descarga,
            comandos::borrar_modelo,
            comandos::elegir_modelo,
            comandos::inspeccionar_hf,
            comandos::anadir_modelo,
            comandos::quitar_propio,
            comandos::hablar,
            comandos::transcribir,
            comandos::corregir_transcripcion,
            comandos::doblar,
            comandos::crear_imagen,
            comandos::crear_video,
            comandos::trabajos,
            comandos::cancelar,
            comandos::voces,
            comandos::guardar_voz,
            comandos::borrar_voz,
            comandos::muestra_voz,
            comandos::historial_voz,
            comandos::mp3_disponible,
            comandos::descargar_mp3,
            comandos::guardar_mp3,
            comandos::proyectos,
            comandos::crear_proyecto,
            comandos::abrir_proyecto,
            comandos::guardar_proyecto,
            comandos::borrar_proyecto,
            comandos::leer_texto,
            comandos::generar_proyecto,
            comandos::exportar_proyecto,
            comandos::archivos,
            comandos::abrir_archivo,
            comandos::mostrar_en_carpeta,
            comandos::borrar_archivo,
            comandos::abrir_enlace,
            comandos::ajustes,
            comandos::guardar_ajustes,
            comandos::buscar_version,
            comandos::descargar_actualizacion,
            comandos::instalar_actualizacion,
            comandos::carpeta_datos,
            comandos::abrir_carpeta_datos,
        ])
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|app, evento| {
            if let RunEvent::Exit = evento {
                if let Some(estado) = app.try_state::<comandos::Estado>() {
                    estado.cerrar();
                }
                // En Mac y Linux no hay Job Object que cierre los motores.
                weddell_nucleo::motores::cerrar_motores();
            }
        }),
        Err(e) => {
            eprintln!("No se pudo abrir Weddell Rustudio: {e}");
            std::process::exit(1);
        }
    }
}
