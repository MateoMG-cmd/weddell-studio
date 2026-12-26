//! Qué IA conviene en cada equipo. Funciones puras: no tocan disco ni red.

use serde::{Deserialize, Serialize};

use crate::catalogo::{Aceleracion, Apartado, Catalogo, Modelo, RendimientoCpu};
use crate::equipo::{Equipo, Gpu, Marca, So};

/// Por qué no hay nada para una Mac con procesador Intel.
pub const MAC_INTEL: &str = "Las Mac con procesador Intel no son compatibles: hace falta un chip de Apple (M1 o más nuevo), porque los motores de IA para Mac se publican para él.";

/// Margen: un equipo de 16 GB informa 15.3 (y algo de margen).
const TOLERANCIA_GB: f32 = 0.9;
/// Disco que debe quedar libre además de lo que se baja.
const DISCO_EXTRA_GB: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Estado {
    Ideal,
    Justo,
    Lento,
    NoAlcanza,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Donde {
    Gpu,
    Mixto,
    Cpu,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evaluacion {
    pub estado: Estado,
    pub donde: Donde,
    pub motivo: String,
}

/// Evalúa un modelo que todavía no se ha bajado.
pub fn evaluar(modelo: &Modelo, equipo: &Equipo) -> Evaluacion {
    let falta = if modelo.archivos.iter().all(|a| a.es_local()) {
        0
    } else {
        modelo.bytes_total()
    };
    evaluar_con(modelo, equipo, falta)
}

/// Igual que [`evaluar`], sabiendo cuántos bytes faltan por bajar (0 si ya está).
pub fn evaluar_con(modelo: &Modelo, equipo: &Equipo, falta_bytes: u64) -> Evaluacion {
    let de = |estado, donde, motivo| Evaluacion {
        estado,
        donde,
        motivo,
    };

    if equipo.so == So::Macos && equipo.arquitectura == "x86_64" {
        return de(Estado::NoAlcanza, Donde::Cpu, MAC_INTEL.to_string());
    }

    let visual = matches!(modelo.apartado, Apartado::Imagen | Apartado::Video);
    if visual && !equipo.sin_motor_visual.is_empty() {
        return de(Estado::NoAlcanza, Donde::Cpu, equipo.sin_motor_visual.clone());
    }

    if falta_bytes > 0 && equipo.disco_libre_gb >= 0.0 {
        let falta_gb = (falta_bytes as f64 / (1u64 << 30) as f64) as f32;
        let necesario = falta_gb + DISCO_EXTRA_GB;
        if equipo.disco_libre_gb < necesario {
            return de(
                Estado::NoAlcanza,
                Donde::Cpu,
                format!(
                    "No cabe en el disco: hacen falta {} GB libres y tienes {} GB. Libera {} GB.",
                    num(necesario),
                    num(equipo.disco_libre_gb),
                    num((necesario - equipo.disco_libre_gb).max(0.1)),
                ),
            );
        }
    }

    let hay_ram = equipo.ram_gb + TOLERANCIA_GB >= modelo.ram_min_gb;
    let gpu = equipo.principal().and_then(|g| utilizable(modelo, equipo, g));

    if let Some((g, vram)) = gpu {
        let tarjeta = if g.marca == Marca::Apple {
            format!("{} GB que tu Mac puede usar para gráficos", num(vram))
        } else {
            format!("{} GB de tu {}", num(vram), nombre_corto(&g.nombre))
        };
        if hay_ram && vram + TOLERANCIA_GB >= modelo.vram_ideal_gb {
            return de(
                Estado::Ideal,
                Donde::Gpu,
                format!("Cabe completo en los {tarjeta}."),
            );
        }
        if hay_ram && vram + TOLERANCIA_GB >= modelo.vram_min_gb {
            return de(
                Estado::Justo,
                Donde::Mixto,
                format!(
                    "Cabe justo en los {tarjeta}: usará también la memoria del equipo e irá más despacio."
                ),
            );
        }
    }

    if !hay_ram {
        return de(
            Estado::NoAlcanza,
            Donde::Cpu,
            format!(
                "Necesita {} GB de memoria RAM y tienes {} GB: faltan {} GB.",
                num(modelo.ram_min_gb),
                num(equipo.ram_gb),
                num(modelo.ram_min_gb - equipo.ram_gb),
            ),
        );
    }

    match modelo.cpu {
        RendimientoCpu::Bien => de(
            Estado::Ideal,
            Donde::Cpu,
            format!(
                "Va bien con tu procesador y tus {} GB de memoria.",
                num(equipo.ram_gb)
            ),
        ),
        RendimientoCpu::Lento => de(
            Estado::Lento,
            Donde::Cpu,
            format!(
                "Funciona con tu procesador y tus {} GB de memoria, pero será lento (estimado).",
                num(equipo.ram_gb)
            ),
        ),
        RendimientoCpu::No => {
            let tienes = match gpu {
                Some((g, vram)) if g.marca == Marca::Apple => {
                    format!("tu Mac puede usar {} GB", num(vram))
                }
                Some((g, vram)) => {
                    format!("tu {} tiene {} GB", nombre_corto(&g.nombre), num(vram))
                }
                None => "tu equipo no tiene una que sirva".to_string(),
            };
            de(
                Estado::NoAlcanza,
                Donde::Cpu,
                format!(
                    "Necesita una tarjeta gráfica con al menos {} GB de memoria y {tienes}.",
                    num(modelo.vram_min_gb)
                ),
            )
        }
    }
}

/// La tarjeta que puede usar este modelo y cuánta memoria le ofrece.
fn utilizable<'a>(modelo: &Modelo, equipo: &Equipo, gpu: &'a Gpu) -> Option<(&'a Gpu, f32)> {
    let admite = |a| modelo.aceleraciones.contains(&a);
    let vulkan = admite(Aceleracion::Vulkan) && !equipo.sin_vulkan;
    let sirve = match gpu.marca {
        Marca::Nvidia => !gpu.integrada && (admite(Aceleracion::Cuda) || vulkan),
        Marca::Amd | Marca::Intel => !gpu.integrada && vulkan,
        Marca::Apple => admite(Aceleracion::Metal),
        Marca::Otra => false,
    };
    let vram = if gpu.marca == Marca::Apple {
        equipo.ram_gb * 0.7
    } else {
        gpu.vram_gb
    };
    sirve.then_some((gpu, vram))
}

/// El id recomendado para un apartado, o `None` si nada alcanza.
pub fn recomendar(apartado: Apartado, modelos: &[Modelo], equipo: &Equipo) -> Option<String> {
    recomendar_por(apartado, modelos, |m| evaluar(m, equipo))
}

/// Igual que [`recomendar`], descontando lo que ya está bajado.
pub fn recomendar_con(
    apartado: Apartado,
    modelos: &[Modelo],
    equipo: &Equipo,
    falta_bytes: impl Fn(&Modelo) -> u64,
) -> Option<String> {
    recomendar_por(apartado, modelos, |m| evaluar_con(m, equipo, falta_bytes(m)))
}

fn recomendar_por(
    apartado: Apartado,
    modelos: &[Modelo],
    evaluar: impl Fn(&Modelo) -> Evaluacion,
) -> Option<String> {
    modelos
        .iter()
        .filter(|m| m.apartado == apartado && m.comercial && !m.propia && !m.oculto)
        .map(|m| (evaluar(m).estado, m))
        .filter(|(estado, _)| *estado != Estado::NoAlcanza)
        .min_by_key(|(estado, m)| {
            let merito = if *estado == Estado::Lento {
                m.velocidad
            } else {
                m.calidad
            };
            (*estado, std::cmp::Reverse(merito), m.bytes_total())
        })
        .map(|(_, m)| m.id.clone())
}

/// 12.0 -> "12", 15.3 -> "15.3".
fn num(v: f32) -> String {
    let v = (v * 10.0).round() / 10.0;
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// "NVIDIA GeForce RTX 3060" -> "RTX 3060".
fn nombre_corto(nombre: &str) -> String {
    let mut n = nombre.replace("(R)", "").replace("(TM)", "");
    for prefijo in ["NVIDIA ", "GeForce ", "AMD ", "Intel "] {
        if let Some(resto) = n.strip_prefix(prefijo) {
            n = resto.to_string();
        }
    }
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() {
        "tarjeta gráfica".to_string()
    } else {
        n
    }
}

/// El modelo con solo las aceleraciones que su motor trae para este sistema,
/// para no prometer tarjeta donde no hay programa que la use.
pub fn para_este_sistema(catalogo: &Catalogo, modelo: &Modelo, equipo: &Equipo) -> Modelo {
    let mut m = modelo.clone();
    let Some(motor) = catalogo.motor(&m.motor).filter(|motor| !motor.integrado) else {
        return m;
    };
    m.aceleraciones.retain(|a| {
        motor
            .variantes
            .iter()
            .any(|v| v.aceleracion == *a && v.so == equipo.so)
    });
    m
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::equipo;

    fn elegidos(e: &Equipo) -> (Option<String>, Option<String>) {
        let c = Catalogo::incluido().unwrap();
        (
            recomendar(Apartado::Imagen, &c.modelos, e),
            recomendar(Apartado::Video, &c.modelos, e),
        )
    }

    fn comprobar(e: Equipo, imagen: Option<&str>, video: Option<&str>) {
        let (i, v) = elegidos(&e);
        assert_eq!((i.as_deref(), v.as_deref()), (imagen, video), "{}", e.cpu);
    }

    fn eval(id: &str, e: &Equipo) -> Evaluacion {
        evaluar(Catalogo::incluido().unwrap().modelo(id).unwrap(), e)
    }

    #[test]
    fn dieciseis_gb_que_informan_15_3() {
        let mut e = equipo::rtx3060();
        e.ram_gb = 15.3;
        // flux2-klein-q8 pide 16 GB de RAM.
        assert_eq!(eval("flux2-klein-q8", &e).estado, Estado::Ideal);
        assert_eq!(eval("wan21-1.3b", &e).estado, Estado::Ideal);
    }

    #[test]
    fn un_modelo_beta_se_recomienda_y_uno_oculto_no() {
        let c = Catalogo::incluido().unwrap();
        let beta = c.modelo("qwen3-tts-1.7b").unwrap();
        let oculto = c.modelo("qwen3-tts-0.6b").unwrap();
        assert!(beta.beta && !beta.oculto && oculto.oculto);
        assert_eq!(
            recomendar(Apartado::Clonar, &c.modelos, &equipo::rtx3060()).as_deref(),
            Some("qwen3-tts-1.7b")
        );
        assert_eq!(recomendar(Apartado::Clonar, std::slice::from_ref(oculto), &equipo::rtx3060()), None);
    }

    #[test]
    fn equipo_de_8_gb_sin_tarjeta() {
        let e = equipo::sin_gpu();
        comprobar(e.clone(), Some("sd15-lcm"), None);
        assert_eq!(eval("sd15-lcm", &e).estado, Estado::Lento);
        let f = eval("flux2-klein-q4", &e);
        assert_eq!(f.estado, Estado::NoAlcanza);
        assert!(f.motivo.contains("12 GB") && f.motivo.contains("7.8"), "{}", f.motivo);
    }

    #[test]
    fn equipo_de_16_gb_con_amd_integrada() {
        let e = equipo::amd_integrada();
        comprobar(e.clone(), Some("sd15-lcm"), None);
        let v = eval("z-image-q4", &e);
        assert_eq!((v.estado, v.donde), (Estado::Lento, Donde::Cpu));
        assert_eq!(eval("wan21-1.3b", &e).estado, Estado::NoAlcanza);
    }

    #[test]
    fn gtx_1650_de_4_gb() {
        let e = equipo::gtx1650();
        comprobar(e.clone(), Some("sd15-lcm"), None);
        let f = eval("flux2-klein-q4", &e);
        assert_eq!((f.estado, f.donde), (Estado::Justo, Donde::Mixto));
        let v = eval("wan21-1.3b", &e);
        assert!(v.motivo.contains("GTX 1650 tiene 4 GB"), "{}", v.motivo);
    }

    #[test]
    fn rtx_3060_de_12_gb() {
        let e = equipo::rtx3060();
        comprobar(e.clone(), Some("z-image-q8"), Some("wan22-5b-q4"));
        assert_eq!(
            eval("z-image-q8", &e).motivo,
            "Cabe completo en los 12 GB de tu RTX 3060."
        );
    }

    #[test]
    fn rtx_4090_de_24_gb() {
        comprobar(equipo::rtx4090(), Some("z-image-q8"), Some("wan22-5b-q8"));
    }

    #[test]
    fn mac_m2_de_16_gb() {
        let e = equipo::mac_m2();
        comprobar(e.clone(), Some("z-image-q8"), Some("wan22-5b-q4"));
        assert_eq!(eval("flux1-schnell-q4", &e).estado, Estado::NoAlcanza);
    }

    #[test]
    fn amd_e_intel_en_windows_y_linux() {
        for so in [So::Windows, So::Linux] {
            let en = |e| equipo::en(e, so);
            comprobar(en(equipo::rx6600()), Some("flux2-klein-q4"), Some("wan22-5b-q4"));
            comprobar(en(equipo::rx7900xtx()), Some("z-image-q8"), Some("wan22-5b-q8"));
            comprobar(en(equipo::arc_b580()), Some("z-image-q8"), Some("wan22-5b-q4"));
            let apu = en(equipo::radeon_780m());
            comprobar(apu.clone(), Some("sd15-lcm"), None);
            assert_eq!(eval("whisper-small", &apu).donde, Donde::Cpu);
            let rx = en(equipo::rx6600());
            assert_eq!(eval("whisper-turbo", &rx).donde, Donde::Gpu);
        }
    }

    #[test]
    fn mac_m1_de_8_gb_y_m4_pro_de_24() {
        comprobar(equipo::mac_m1(), Some("sd15-lcm"), None);
        comprobar(equipo::mac_m4_pro(), Some("z-image-q8"), Some("wan22-5b-q8"));
        let mut intel = equipo::mac_m1();
        intel.arquitectura = "x86_64".into();
        comprobar(intel.clone(), None, None);
        assert_eq!(eval("supertonic-3", &intel).motivo, MAC_INTEL);
    }

    #[test]
    fn sistema_viejo_no_recomienda_imagen_en_el_equipo() {
        let mut e = equipo::mac_m4_pro();
        e.sin_motor_visual = "pide macOS 26".into();
        comprobar(e.clone(), None, None);
        assert_eq!(eval("sd15-lcm", &e).motivo, "pide macOS 26");
        assert_eq!(eval("whisper-small", &e).estado, Estado::Ideal);
    }

    #[test]
    fn linux_sin_vulkan_no_promete_tarjeta() {
        let mut e = equipo::en(equipo::rx6600(), So::Linux);
        e.sin_vulkan = true;
        assert_eq!(eval("sd15-lcm", &e).donde, Donde::Cpu);
    }

    #[test]
    fn disco_lleno() {
        let e = equipo::disco_lleno();
        comprobar(e.clone(), None, None);
        let v = eval("sd15-lcm", &e);
        assert_eq!(v.estado, Estado::NoAlcanza);
        assert!(v.motivo.contains("tienes 1.5 GB"), "{}", v.motivo);
        // Lo que ya está bajado no necesita disco.
        let c = Catalogo::incluido().unwrap();
        let m = c.modelo("sd15-lcm").unwrap();
        assert_eq!(evaluar_con(m, &e, 0).estado, Estado::Ideal);
    }

    #[test]
    fn en_voz_se_recomienda_pocket() {
        let c = Catalogo::incluido().unwrap();
        for e in [equipo::sin_gpu(), equipo::amd_integrada(), equipo::rtx3060(), equipo::mac_m1()] {
            let r = recomendar(Apartado::Voz, &c.modelos, &e);
            assert_eq!(r.as_deref(), Some("pocket-es"), "{}", e.cpu);
        }
    }

    #[test]
    fn propios_y_no_comerciales_no_se_recomiendan() {
        let mut modelos = Catalogo::incluido().unwrap().modelos;
        for m in &mut modelos {
            if m.id == "z-image-q8" {
                m.comercial = false;
            }
            if m.id == "flux2-klein-q4" || m.id == "z-image-q4" {
                m.propia = true;
            }
        }
        let r = recomendar(Apartado::Imagen, &modelos, &equipo::rtx3060());
        assert_eq!(r.as_deref(), Some("flux2-klein-q8"));
    }
}
