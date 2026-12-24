//! Qué equipo tiene el usuario: procesador, memoria, disco y tarjetas gráficas.

use std::path::Path;

use serde::{Deserialize, Serialize};

const GIB: f64 = (1u64 << 30) as f64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum So {
    #[default]
    Windows,
    Macos,
    Linux,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Marca {
    Nvidia,
    Amd,
    Intel,
    Apple,
    #[default]
    Otra,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nivel {
    #[default]
    Basico,
    Medio,
    Alto,
    Estudio,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gpu {
    pub nombre: String,
    pub marca: Marca,
    pub vram_gb: f32,
    pub integrada: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Equipo {
    pub so: So,
    pub arquitectura: String,
    pub cpu: String,
    pub nucleos: u32,
    pub hilos: u32,
    pub ram_gb: f32,
    pub ram_libre_gb: f32,
    /// Un valor negativo significa que no se pudo medir.
    pub disco_libre_gb: f32,
    pub gpus: Vec<Gpu>,
    pub gpu_principal: Option<usize>,
    pub nivel: Nivel,
    /// Linux sin la biblioteca de Vulkan: la tarjeta no se puede usar por ahí.
    pub sin_vulkan: bool,
    /// Vacío, o por qué este sistema no puede con el motor de imagen y video.
    pub sin_motor_visual: String,
}

impl Equipo {
    pub fn principal(&self) -> Option<&Gpu> {
        self.gpu_principal.and_then(|i| self.gpus.get(i))
    }
}

/// Mira el equipo real. `datos` sirve para medir el disco donde se guardará todo.
/// Si existe `WEDDELL_EQUIPO` (JSON de [`Equipo`]), se simula ese equipo.
pub fn detectar(datos: &Path) -> Equipo {
    if let Some(e) = std::env::var("WEDDELL_EQUIPO").ok().and_then(|t| simulado(&t)) {
        return e;
    }
    let mut sistema = sysinfo::System::new();
    sistema.refresh_memory();
    sistema.refresh_cpu_all();
    let hilos = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1);
    let so = if cfg!(target_os = "windows") {
        So::Windows
    } else if cfg!(target_os = "macos") {
        So::Macos
    } else {
        So::Linux
    };
    let ram_gb = gb(sistema.total_memory());
    let cpu = sistema
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_default();
    let gpus = detectar_gpus(&cpu, ram_gb);
    let gpu_principal = elegir_principal(&gpus);
    let mut equipo = Equipo {
        so,
        arquitectura: std::env::consts::ARCH.to_string(),
        cpu,
        nucleos: sysinfo::System::physical_core_count().map_or(hilos, |n| n as u32),
        hilos,
        ram_gb,
        ram_libre_gb: gb(sistema.available_memory()),
        disco_libre_gb: disco_libre(datos).map_or(-1.0, gb),
        gpus,
        gpu_principal,
        nivel: Nivel::Basico,
        sin_vulkan: cfg!(target_os = "linux") && !hay_libvulkan(),
        sin_motor_visual: falta_para_el_motor_visual(so),
    };
    equipo.nivel = nivel(&equipo);
    equipo
}

/// Interpreta el JSON de `WEDDELL_EQUIPO`; completa lo que se pueda deducir.
fn simulado(json: &str) -> Option<Equipo> {
    let valor: serde_json::Value = serde_json::from_str(json).ok()?;
    let mut e: Equipo = serde_json::from_value(valor.clone()).ok()?;
    if valor.get("arquitectura").is_none() {
        e.arquitectura = std::env::consts::ARCH.to_string();
    }
    if valor.get("disco_libre_gb").is_none() {
        e.disco_libre_gb = -1.0;
    }
    if valor.get("gpu_principal").is_none() {
        e.gpu_principal = elegir_principal(&e.gpus);
    }
    if valor.get("nivel").is_none() {
        e.nivel = nivel(&e);
    }
    Some(e)
}

fn gb(bytes: u64) -> f32 {
    (bytes as f64 / GIB * 10.0).round() as f32 / 10.0
}

/// Bytes libres en el disco que contiene `ruta` (exista ya o no).
pub fn disco_libre(ruta: &Path) -> Option<u64> {
    let ruta = std::path::absolute(ruta).ok()?;
    // Se resuelven los enlaces de la parte que ya existe.
    let real = ruta
        .ancestors()
        .find_map(|a| {
            let real = a.canonicalize().ok()?;
            Some(real.join(ruta.strip_prefix(a).ok()?))
        })
        .unwrap_or(ruta);
    let texto = comparable(&real);
    let discos = sysinfo::Disks::new_with_refreshed_list();
    discos
        .list()
        .iter()
        .filter(|d| Path::new(&texto).starts_with(comparable(d.mount_point())))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
}

/// Quita el prefijo `\\?\` de Windows y ahí ignora mayúsculas.
fn comparable(ruta: &Path) -> String {
    let t = ruta.to_string_lossy();
    if cfg!(windows) {
        t.strip_prefix(r"\\?\").unwrap_or(&t).to_lowercase()
    } else {
        t.into_owned()
    }
}

/// La dedicada con más memoria; si no hay, la primera que haya.
pub fn elegir_principal(gpus: &[Gpu]) -> Option<usize> {
    gpus.iter()
        .enumerate()
        .filter(|(_, g)| !g.integrada || g.marca == Marca::Apple)
        .max_by(|a, b| a.1.vram_gb.total_cmp(&b.1.vram_gb))
        .map(|(i, _)| i)
        .or_else(|| (!gpus.is_empty()).then_some(0))
}

/// Clasificación orientativa del equipo.
pub fn nivel(e: &Equipo) -> Nivel {
    let vram = match e.principal() {
        Some(g) if g.marca == Marca::Apple => e.ram_gb * 0.7,
        Some(g) if !g.integrada => g.vram_gb,
        _ => 0.0,
    };
    if vram >= 19.4 && e.ram_gb >= 31.4 {
        Nivel::Estudio
    } else if vram >= 9.4 && e.ram_gb >= 15.0 {
        Nivel::Alto
    } else if vram >= 3.4 || e.ram_gb >= 15.0 {
        Nivel::Medio
    } else {
        Nivel::Basico
    }
}

/// `integrada` es lo que dice el sistema sobre el tipo de adaptador. Si no lo
/// dice, AMD o Intel con menos de 2.5 GB propios cuenta como integrada. El
/// tamaño solo no basta: una APU puede tener 4 GB reservados en el BIOS.
fn nueva_gpu(nombre: String, marca: Marca, vram_bytes: u64, integrada: Option<bool>) -> Gpu {
    let vram_gb = gb(vram_bytes);
    Gpu {
        nombre,
        marca,
        vram_gb,
        integrada: matches!(marca, Marca::Amd | Marca::Intel)
            && integrada.unwrap_or(vram_gb < 2.5),
    }
}

/// El programa de imagen y video pide macOS 26 y, en Linux, glibc 2.38.
fn falta_para_el_motor_visual(so: So) -> String {
    let version = match so {
        So::Macos => sysinfo::System::os_version().and_then(|v| leer_version(&v)),
        So::Linux => version_de_glibc(),
        So::Windows => None,
    };
    motor_visual_segun(so, version)
}

/// `26.0.1` -> (26, 0).
fn leer_version(texto: &str) -> Option<(u32, u32)> {
    let mut p = texto.trim().split('.');
    let mayor = p.next()?.parse().ok()?;
    Some((mayor, p.next().and_then(|n| n.parse().ok()).unwrap_or(0)))
}

/// Sin saber la versión no se descarta nada.
fn motor_visual_segun(so: So, version: Option<(u32, u32)>) -> String {
    match (so, version) {
        (So::Macos, Some(v)) if v < (26, 0) => "Crear imágenes y video en tu Mac necesita macOS 26 o más nuevo. Puedes actualizar macOS o usar «En la nube».".into(),
        (So::Linux, Some(v)) if v < (2, 38) => "Crear imágenes y video en tu equipo necesita un Linux más reciente (Ubuntu 24.04, Fedora 39 o posterior). Puedes usar «En la nube».".into(),
        _ => String::new(),
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn version_de_glibc() -> Option<(u32, u32)> {
    // SAFETY: devuelve una cadena fija de la propia biblioteca.
    let v = unsafe { std::ffi::CStr::from_ptr(libc::gnu_get_libc_version()) };
    leer_version(&v.to_string_lossy())
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn version_de_glibc() -> Option<(u32, u32)> {
    None
}

#[cfg(target_os = "linux")]
fn hay_libvulkan() -> bool {
    let carpetas = [
        "/usr/lib/x86_64-linux-gnu",
        "/lib/x86_64-linux-gnu",
        "/usr/lib64",
        "/usr/lib",
        "/usr/local/lib",
    ];
    let extra = std::env::var_os("LD_LIBRARY_PATH").unwrap_or_default();
    carpetas
        .iter()
        .map(std::path::PathBuf::from)
        .chain(std::env::split_paths(&extra))
        .any(|c| c.join("libvulkan.so.1").exists())
}

#[cfg(not(target_os = "linux"))]
fn hay_libvulkan() -> bool {
    true
}

#[cfg(any(windows, target_os = "linux", test))]
fn marca_de_fabricante(id: u32) -> Marca {
    match id {
        0x10DE => Marca::Nvidia,
        0x1002 | 0x1022 => Marca::Amd,
        0x8086 => Marca::Intel,
        _ => Marca::Otra,
    }
}

#[cfg(windows)]
fn detectar_gpus(_cpu: &str, _ram_gb: f32) -> Vec<Gpu> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    };

    let mut gpus = Vec::new();
    let mut vistos = Vec::new();
    // SAFETY: llamadas COM de DXGI; cada interfaz se libera sola al salir.
    unsafe {
        let Ok(fabrica) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return gpus;
        };
        for indice in 0.. {
            let Ok(adaptador) = fabrica.EnumAdapters1(indice) else {
                break;
            };
            let Ok(d) = adaptador.GetDesc1() else {
                continue;
            };
            let luid = (d.AdapterLuid.HighPart, d.AdapterLuid.LowPart);
            let fin = d.Description.iter().position(|&c| c == 0).unwrap_or(d.Description.len());
            let nombre = String::from_utf16_lossy(&d.Description[..fin]).trim().to_string();
            // 0x1414:0x8C es el "Microsoft Basic Render Driver".
            let es_software = d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0
                || (d.VendorId == 0x1414 && d.DeviceId == 0x8C)
                || nombre.contains("Basic Render");
            if es_software || vistos.contains(&luid) {
                continue;
            }
            vistos.push(luid);
            let marca = marca_de_fabricante(d.VendorId);
            // Cargar Direct3D tarda: solo se pregunta donde hay duda.
            let uma = matches!(marca, Marca::Amd | Marca::Intel)
                .then(|| memoria_unificada(&adaptador))
                .flatten();
            gpus.push(nueva_gpu(nombre, marca, d.DedicatedVideoMemory as u64, uma));
        }
    }
    gpus
}

/// Lo que Direct3D 12 llama UMA: la tarjeta comparte la memoria del procesador.
#[cfg(windows)]
fn memoria_unificada(adaptador: &windows::Win32::Graphics::Dxgi::IDXGIAdapter1) -> Option<bool> {
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
    use windows::Win32::Graphics::Direct3D12::{
        D3D12CreateDevice, ID3D12Device, D3D12_FEATURE_ARCHITECTURE,
        D3D12_FEATURE_DATA_ARCHITECTURE,
    };

    let mut dispositivo: Option<ID3D12Device> = None;
    // SAFETY: el adaptador es válido y la estructura es del tamaño que se declara.
    unsafe {
        D3D12CreateDevice(adaptador, D3D_FEATURE_LEVEL_11_0, &mut dispositivo).ok()?;
        let mut datos = D3D12_FEATURE_DATA_ARCHITECTURE::default();
        dispositivo?
            .CheckFeatureSupport(
                D3D12_FEATURE_ARCHITECTURE,
                std::ptr::from_mut(&mut datos).cast(),
                std::mem::size_of_val(&datos) as u32,
            )
            .ok()?;
        Some(datos.UMA.as_bool())
    }
}

#[cfg(target_os = "macos")]
fn detectar_gpus(cpu: &str, ram_gb: f32) -> Vec<Gpu> {
    // Solo Apple Silicon: la memoria es compartida con el procesador.
    if std::env::consts::ARCH != "aarch64" {
        return Vec::new();
    }
    let nombre = if cpu.is_empty() { "Apple".to_string() } else { cpu.to_string() };
    vec![Gpu {
        nombre,
        marca: Marca::Apple,
        vram_gb: ram_gb,
        integrada: true,
    }]
}

#[cfg(target_os = "linux")]
fn detectar_gpus(_cpu: &str, _ram_gb: f32) -> Vec<Gpu> {
    let mut gpus = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| leer_nvidia_smi(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default();
    let hay_nvidia = !gpus.is_empty();
    gpus.extend(leer_drm(Path::new("/sys/class/drm"), hay_nvidia));
    gpus
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn detectar_gpus(_cpu: &str, _ram_gb: f32) -> Vec<Gpu> {
    Vec::new()
}

/// Líneas `nombre, MiB` de nvidia-smi.
#[cfg(any(target_os = "linux", test))]
fn leer_nvidia_smi(salida: &str) -> Vec<Gpu> {
    salida
        .lines()
        .filter_map(|l| {
            let (nombre, mib) = l.rsplit_once(',')?;
            let mib: u64 = mib.trim().parse().ok()?;
            Some(nueva_gpu(nombre.trim().to_string(), Marca::Nvidia, mib << 20, None))
        })
        .collect()
}

#[cfg(any(target_os = "linux", test))]
fn leer_drm(carpeta: &Path, sin_nvidia: bool) -> Vec<Gpu> {
    let Ok(entradas) = std::fs::read_dir(carpeta) else {
        return Vec::new();
    };
    let mut tarjetas: Vec<_> = entradas
        .flatten()
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n.strip_prefix("card")
                .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(|e| e.path().join("device"))
        .collect();
    tarjetas.sort();
    tarjetas
        .iter()
        .filter_map(|d| {
            let id = std::fs::read_to_string(d.join("vendor")).ok()?;
            let id = u32::from_str_radix(id.trim().trim_start_matches("0x"), 16).ok()?;
            let marca = marca_de_fabricante(id);
            if marca == Marca::Otra || (marca == Marca::Nvidia && sin_nvidia) {
                return None;
            }
            Some(match marca {
                Marca::Amd => tarjeta_amd(d),
                Marca::Intel => tarjeta_intel(d),
                _ => nueva_gpu("Tarjeta NVIDIA".into(), marca, vram_amdgpu(d), None),
            })
        })
        .collect()
}

/// Solo el controlador de AMD publica este archivo.
#[cfg(any(target_os = "linux", test))]
fn vram_amdgpu(d: &Path) -> u64 {
    std::fs::read_to_string(d.join("mem_info_vram_total"))
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0)
}

#[cfg(any(target_os = "linux", test))]
fn tarjeta_amd(d: &Path) -> Gpu {
    let apu = es_apu(d).then_some(true);
    nueva_gpu("Gráfica AMD".into(), Marca::Amd, vram_amdgpu(d), apu)
}

/// Dos señales de una APU: solo ellas tienen el sensor `vddnb`, y cuelgan del
/// puente interno `00:08.1` del procesador.
#[cfg(any(target_os = "linux", test))]
fn es_apu(d: &Path) -> bool {
    let puente = d.canonicalize().is_ok_and(|r| tras_el_puente_de_amd(&r));
    puente
        || std::fs::read_dir(d.join("hwmon")).is_ok_and(|l| {
            l.flatten().any(|h| {
                std::fs::read_to_string(h.path().join("in1_label"))
                    .is_ok_and(|t| t.trim() == "vddnb")
            })
        })
}

#[cfg(any(target_os = "linux", test))]
fn tras_el_puente_de_amd(ruta: &Path) -> bool {
    ruta.parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == "0000:00:08.1")
}

/// La integrada de Intel está siempre en `00:02.0`; una Arc, detrás de un puente.
/// Intel no publica cuánta memoria tiene: se deduce del id PCI o del tamaño de
/// la ventana (BAR) por la que el procesador la ve.
#[cfg(any(target_os = "linux", test))]
fn tarjeta_intel(d: &Path) -> Gpu {
    let leer = |n: &str| std::fs::read_to_string(d.join(n)).unwrap_or_default();
    let id = u32::from_str_radix(leer("device").trim().trim_start_matches("0x"), 16).unwrap_or(0);
    let en_la_placa = leer("uevent")
        .lines()
        .any(|l| l.trim() == "PCI_SLOT_NAME=0000:00:02.0");
    // Familias DG1, Alchemist y Battlemage.
    let arc = matches!(id >> 8, 0x49 | 0x56 | 0xE2);
    let dedicada = arc || (!en_la_placa && !leer("uevent").is_empty());
    if !dedicada {
        return nueva_gpu("Gráfica Intel".into(), Marca::Intel, 0, Some(true));
    }
    let (nombre, gib) = match id {
        0xE20B => ("Intel Arc B580", 12),
        0xE20C => ("Intel Arc B570", 10),
        0xE211 => ("Intel Arc Pro B60", 24),
        0xE212 => ("Intel Arc Pro B50", 16),
        0x56A1 => ("Intel Arc A750", 8),
        0x56A2 => ("Intel Arc A580", 8),
        0x56A5 => ("Intel Arc A380", 6),
        0x56A6 => ("Intel Arc A310", 4),
        0x56A0 => ("Intel Arc A770", 0),
        _ => ("Intel Arc", 0),
    };
    let vram = if gib > 0 {
        gib << 30
    } else {
        bar_mayor(&leer("resource"))
    };
    nueva_gpu(nombre.into(), Marca::Intel, vram, Some(false))
}

/// El tamaño de la mayor región de memoria `prefetchable` de `resource`
/// (líneas `inicio fin banderas`). Con BAR redimensionable es toda la VRAM.
#[cfg(any(target_os = "linux", test))]
fn bar_mayor(texto: &str) -> u64 {
    let hex = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok();
    texto
        .lines()
        .take(6)
        .filter_map(|l| {
            let mut p = l.split_whitespace();
            let (inicio, fin, banderas) = (hex(p.next()?)?, hex(p.next()?)?, hex(p.next()?)?);
            (banderas & 0x2000 != 0 && fin > inicio).then(|| fin - inicio + 1)
        })
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn integrada_y_principal() {
        let a = nueva_gpu("Radeon Graphics".into(), marca_de_fabricante(0x1002), 512 << 20, None);
        let b = nueva_gpu("RX 6600".into(), Marca::Amd, 8 << 30, None);
        assert!(a.integrada && !b.integrada);
        assert_eq!(elegir_principal(&[a.clone(), b]), Some(1));
        assert_eq!(elegir_principal(&[a]), Some(0));
        assert_eq!(elegir_principal(&[]), None);
    }

    #[test]
    fn nvidia_smi_y_drm() {
        let g = leer_nvidia_smi("NVIDIA GeForce RTX 3060, 12288\nbasura\n");
        assert_eq!((g.len(), g[0].vram_gb), (1, 12.0));
        let d = crate::pruebas::carpeta("drm");
        let dev = d.join("card0").join("device");
        std::fs::create_dir_all(&dev).unwrap();
        std::fs::create_dir_all(d.join("card0-HDMI-A-1")).unwrap();
        std::fs::write(dev.join("vendor"), "0x1002\n").unwrap();
        std::fs::write(dev.join("mem_info_vram_total"), format!("{}\n", 8u64 << 30)).unwrap();
        let g = leer_drm(&d, false);
        assert_eq!((g.len(), g[0].marca, g[0].vram_gb), (1, Marca::Amd, 8.0));
    }

    /// Una tarjeta como la publica Linux en `/sys/class/drm`.
    fn tarjeta(nombre: &str, archivos: &[(&str, &str)]) -> Gpu {
        let d = crate::pruebas::carpeta(nombre);
        for (ruta, texto) in archivos {
            let r = d.join("card1").join("device").join(ruta);
            std::fs::create_dir_all(r.parent().unwrap()).unwrap();
            std::fs::write(r, texto).unwrap();
        }
        leer_drm(&d, false).remove(0)
    }

    #[test]
    fn linux_distingue_apu_de_dedicada() {
        let gib = |n: u64| (n << 30).to_string();
        let rx = tarjeta(
            "rx6600",
            &[("vendor", "0x1002"), ("mem_info_vram_total", &gib(8))],
        );
        assert_eq!((rx.vram_gb, rx.integrada), (8.0, false));
        let xtx = tarjeta(
            "7900xtx",
            &[("vendor", "0x1002"), ("mem_info_vram_total", &gib(24))],
        );
        assert_eq!((xtx.vram_gb, xtx.integrada), (24.0, false));
        // 780M con 4 GB reservados en el BIOS: sigue siendo integrada.
        let apu = tarjeta(
            "780m",
            &[
                ("vendor", "0x1002"),
                ("mem_info_vram_total", &gib(4)),
                ("hwmon/hwmon3/in1_label", "vddnb\n"),
            ],
        );
        assert_eq!((apu.vram_gb, apu.integrada), (4.0, true));
        assert!(tras_el_puente_de_amd(Path::new(
            "/sys/devices/pci0000:00/0000:00:08.1/0000:c1:00.0"
        )));
        assert!(!tras_el_puente_de_amd(Path::new(
            "/sys/devices/pci0000:00/0000:00:01.1/0000:01:00.0/0000:03:00.0"
        )));
    }

    #[test]
    fn linux_distingue_arc_de_la_integrada_de_intel() {
        let arc = tarjeta(
            "b580",
            &[
                ("vendor", "0x8086"),
                ("device", "0xe20b\n"),
                ("uevent", "PCI_SLOT_NAME=0000:03:00.0\n"),
            ],
        );
        assert_eq!((arc.vram_gb, arc.integrada), (12.0, false));
        // Sin id conocido, la VRAM sale de la ventana prefetchable.
        let a770 = tarjeta(
            "a770",
            &[
                ("vendor", "0x8086"),
                ("device", "0x56a0"),
                (
                    "resource",
                    "0x000000a0000000 0x000000a0ffffff 0x0000000000140204\n\
                     0x0000006000000000 0x00000063ffffffff 0x000000000014220c\n",
                ),
            ],
        );
        assert_eq!((a770.vram_gb, a770.integrada), (16.0, false));
        let uhd = tarjeta(
            "uhd",
            &[
                ("vendor", "0x8086"),
                ("device", "0x9a49"),
                ("uevent", "PCI_SLOT_NAME=0000:00:02.0\n"),
            ],
        );
        assert!(uhd.integrada);
    }

    /// Lo que informa Windows: el tipo de adaptador (UMA) manda sobre el tamaño.
    #[test]
    fn windows_decide_por_el_tipo_de_adaptador() {
        let apu = nueva_gpu("Radeon 780M".into(), Marca::Amd, 4 << 30, Some(true));
        assert!(apu.integrada);
        for (nombre, marca, gib) in [
            ("RX 6600", Marca::Amd, 8),
            ("RX 7900 XTX", Marca::Amd, 24),
            ("Arc B580", Marca::Intel, 12),
        ] {
            assert!(!nueva_gpu(nombre.into(), marca, gib << 30, Some(false)).integrada);
        }
    }

    #[test]
    fn motor_visual_segun_la_version() {
        let falta = |so, v: &str| !motor_visual_segun(so, leer_version(v)).is_empty();
        assert!(falta(So::Macos, "15.5") && !falta(So::Macos, "26.0.1"));
        assert!(falta(So::Linux, "2.35") && !falta(So::Linux, "2.39"));
        assert!(!falta(So::Windows, "10.0") && !falta(So::Linux, ""));
    }

    #[test]
    fn equipo_simulado() {
        let e = simulado(
            r#"{"so":"linux","ram_gb":31.3,"gpus":[{"nombre":"RTX","marca":"nvidia","vram_gb":24}]}"#,
        )
        .unwrap();
        assert_eq!(e.gpu_principal, Some(0));
        assert!(e.disco_libre_gb < 0.0);
        assert!(simulado("no es json").is_none());
    }

    #[test]
    fn mide_el_disco_de_una_carpeta_que_no_existe() {
        let d = crate::pruebas::carpeta("disco").join("aún no existe");
        assert!(disco_libre(&d).unwrap() > 0);
    }
}
