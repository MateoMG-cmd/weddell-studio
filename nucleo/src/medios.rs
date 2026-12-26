//! Audio en WAV y llamadas a ffmpeg.

use std::ffi::OsString;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::motores::{comando, ejecutar};
use crate::rutas::Rutas;
use crate::trabajos::Contexto;
use crate::{Error, Resultado};

/// Ejecuta ffmpeg con estos argumentos (añade `-y` y calla los avisos).
pub async fn ffmpeg(
    programa: &Path,
    args: &[OsString],
    rutas: &Rutas,
    ctx: &Contexto,
) -> Resultado<()> {
    let mut c = comando(programa);
    c.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
        .args(args);
    ejecutar(c, "FFmpeg", rutas, ctx, &mut |_| {}).await
}

/// Construye la lista de argumentos mezclando textos y rutas.
#[macro_export]
macro_rules! args {
    ($($a:expr),* $(,)?) => {
        vec![$(::std::ffi::OsString::from($a)),*]
    };
}

/// Duración en segundos, según lo que informa `ffmpeg -i`.
pub async fn duracion(programa: &Path, archivo: &Path) -> Resultado<f64> {
    let salida = comando(programa)
        .args(["-hide_banner", "-i"])
        .arg(archivo)
        .output()
        .await?;
    String::from_utf8_lossy(&salida.stderr)
        .lines()
        .find_map(|l| leer_duracion(l.trim().strip_prefix("Duration: ")?))
        .ok_or_else(|| Error::nuevo("No se pudo leer ese archivo. ¿Es un audio o un video?"))
}

fn leer_duracion(t: &str) -> Option<f64> {
    let mut partes = t.split(',').next()?.split(':');
    let h: f64 = partes.next()?.parse().ok()?;
    let m: f64 = partes.next()?.parse().ok()?;
    let s: f64 = partes.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

/// El primer codificador de video que tenga este ffmpeg.
pub async fn codificador_mp4(programa: &Path) -> &'static str {
    let lista = comando(programa)
        .args(["-hide_banner", "-encoders"])
        .output()
        .await
        .map(|s| String::from_utf8_lossy(&s.stdout).into_owned())
        .unwrap_or_default();
    let preferidos: &[&str] = if cfg!(windows) {
        &["libx264", "h264_mf", "libopenh264", "libvpx-vp9"]
    } else if cfg!(target_os = "macos") {
        // El codificador del chip: rápido y sin depender de la compilación.
        &["h264_videotoolbox", "libx264", "libopenh264", "libvpx-vp9"]
    } else {
        &["libx264", "libopenh264", "libvpx-vp9"]
    };
    preferidos
        .iter()
        .find(|c| lista.split_whitespace().any(|p| p == **c))
        .copied()
        .unwrap_or("mpeg4")
}

/// Dónde están las muestras de un WAV PCM de 16 bits, sin cargarlo.
#[derive(Debug, Clone, Copy)]
pub struct CabeceraWav {
    pub frecuencia: u32,
    pub canales: u16,
    /// Posición y bytes de las muestras.
    pub inicio: u64,
    pub bytes: u64,
}

impl CabeceraWav {
    /// Muestras por canal.
    pub fn muestras(&self) -> u64 {
        self.bytes / (2 * u64::from(self.canales))
    }

    pub fn segundos(&self) -> f64 {
        self.muestras() as f64 / f64::from(self.frecuencia)
    }
}

pub fn cabecera_wav(ruta: &Path) -> Resultado<CabeceraWav> {
    let mal = || Error::nuevo("El audio generado no se pudo leer.");
    let mut f = std::fs::File::open(ruta)?;
    let total = f.metadata()?.len();
    let mut riff = [0; 12];
    f.read_exact(&mut riff).map_err(|_| mal())?;
    if &riff[..4] != b"RIFF" || &riff[8..] != b"WAVE" {
        return Err(mal());
    }
    let (mut i, mut canales, mut frecuencia) = (12u64, 1u16, 0u32);
    loop {
        let mut trozo = [0; 8];
        f.seek(SeekFrom::Start(i))?;
        f.read_exact(&mut trozo).map_err(|_| mal())?;
        let tam = u64::from(u32::from_le_bytes([trozo[4], trozo[5], trozo[6], trozo[7]]));
        match &trozo[..4] {
            b"fmt " if tam >= 16 => {
                let mut c = [0; 16];
                f.read_exact(&mut c).map_err(|_| mal())?;
                canales = u16::from_le_bytes([c[2], c[3]]).max(1);
                frecuencia = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
                if u16::from_le_bytes([c[14], c[15]]) != 16 {
                    return Err(mal());
                }
            }
            b"data" if frecuencia > 0 => {
                return Ok(CabeceraWav {
                    frecuencia,
                    canales,
                    inicio: i + 8,
                    bytes: tam.min(total.saturating_sub(i + 8)),
                });
            }
            _ => {}
        }
        i += 8 + tam + (tam & 1);
    }
}

/// La cabecera de un WAV mono de 16 bits con `datos` bytes de muestras.
pub(crate) fn escribir_cabecera(f: &mut impl Write, datos: u32, frecuencia: u32) -> Resultado<()> {
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + datos).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?; // PCM
    f.write_all(&1u16.to_le_bytes())?; // mono
    f.write_all(&frecuencia.to_le_bytes())?;
    f.write_all(&(frecuencia * 2).to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&datos.to_le_bytes())?;
    Ok(())
}

/// Escribe un WAV mono de 16 bits.
pub fn escribir_wav(ruta: &Path, muestras: &[f32], frecuencia: u32) -> Resultado<()> {
    let datos = u32::try_from(muestras.len() * 2)
        .map_err(|_| Error::nuevo("El audio es demasiado largo para un WAV."))?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(ruta)?);
    escribir_cabecera(&mut f, datos, frecuencia)?;
    for m in muestras {
        f.write_all(&((m.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())?;
    }
    f.flush()?;
    Ok(())
}

/// Lee un WAV PCM de 16 bits; devuelve las muestras (primer canal) y la frecuencia.
pub fn leer_wav(ruta: &Path) -> Resultado<(Vec<f32>, u32)> {
    let mal = || Error::nuevo("El audio generado no se pudo leer.");
    let mut b = Vec::new();
    std::fs::File::open(ruta)?.read_to_end(&mut b)?;
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err(mal());
    }
    let (mut i, mut canales, mut frecuencia) = (12, 1usize, 0u32);
    while i + 8 <= b.len() {
        let tam = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        let cuerpo = &b[i + 8..(i + 8).saturating_add(tam).min(b.len())];
        match &b[i..i + 4] {
            b"fmt " if cuerpo.len() >= 16 => {
                canales = usize::from(u16::from_le_bytes([cuerpo[2], cuerpo[3]])).max(1);
                frecuencia = u32::from_le_bytes([cuerpo[4], cuerpo[5], cuerpo[6], cuerpo[7]]);
                if u16::from_le_bytes([cuerpo[14], cuerpo[15]]) != 16 {
                    return Err(mal());
                }
            }
            b"data" if frecuencia > 0 => {
                let muestras = cuerpo
                    .chunks_exact(2 * canales)
                    .map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0)
                    .collect();
                return Ok((muestras, frecuencia));
            }
            _ => {}
        }
        i += 8 + tam + (tam & 1);
    }
    Err(mal())
}

/// Cambia la frecuencia de muestreo (seno cardinal con ventana de Hann).
pub fn remuestrear(muestras: &[f32], de: u32, a: u32) -> Vec<f32> {
    if de == a || de == 0 || a == 0 || muestras.is_empty() {
        return muestras.to_vec();
    }
    let paso = f64::from(de) / f64::from(a);
    // Al bajar de frecuencia se quita antes lo que ya no cabe.
    let corte = (1.0 / paso).min(1.0);
    let medio = 16.0 / corte;
    let largo = (muestras.len() as f64 / paso).round() as usize;
    (0..largo)
        .map(|i| {
            let centro = i as f64 * paso;
            let desde = (centro - medio).ceil().max(0.0) as usize;
            let hasta = ((centro + medio).floor() as usize).min(muestras.len() - 1);
            let (mut suma, mut pesos) = (0.0, 0.0);
            for (j, m) in muestras.iter().enumerate().take(hasta + 1).skip(desde) {
                let d = j as f64 - centro;
                let x = std::f64::consts::PI * d * corte;
                let seno = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
                let peso = seno * (0.5 + 0.5 * (std::f64::consts::PI * d / medio).cos());
                suma += f64::from(*m) * peso;
                pesos += peso;
            }
            if pesos.abs() < 1e-9 { 0.0 } else { (suma / pesos) as f32 }
        })
        .collect()
}

/// Cambia la duración sin cambiar el tono (WSOLA): con `velocidad` 2 dura la
/// mitad. Trozos de 30 ms solapados a la mitad, cada uno tomado donde mejor
/// continúa al anterior (hasta 10 ms antes o después). Con 1.0 no toca nada.
pub fn cambiar_velocidad(muestras: &[f32], frecuencia: u32, velocidad: f32) -> Vec<f32> {
    let velocidad = if velocidad.is_finite() {
        f64::from(velocidad.clamp(0.5, 2.0))
    } else {
        1.0
    };
    let paso = (frecuencia as usize * 15 / 1000).max(8);
    let trozo = 2 * paso;
    let margen = frecuencia as usize / 100;
    if (velocidad - 1.0).abs() < 0.001 || muestras.len() <= trozo + margen {
        return muestras.to_vec();
    }
    let largo = (muestras.len() as f64 / velocidad).round() as usize;
    let ultimo = muestras.len() - trozo;
    // Hann periódica: dos mitades solapadas suman 1.
    let ventana: Vec<f32> = (0..trozo)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / trozo as f32).cos())
        .collect();
    // Parecido de dos trozos, mirando una de cada `salto` muestras.
    let parecido = |a: usize, b: usize, salto: usize| {
        let (mut cruz, mut energia) = (0.0f32, 1e-9f32);
        for i in (0..trozo).step_by(salto) {
            let x = muestras[a + i];
            cruz += x * muestras[b + i];
            energia += x * x;
        }
        cruz / energia.sqrt()
    };
    let mut salida = vec![0.0f32; largo + trozo];
    let mut anterior = 0;
    for k in 0..largo.div_ceil(paso) {
        let donde = if k == 0 {
            0
        } else {
            let ideal = ((k * paso) as f64 * velocidad) as usize;
            let (desde, hasta) = (ideal.saturating_sub(margen).min(ultimo), (ideal + margen).min(ultimo));
            // Como seguiría sonando el trozo anterior.
            let seguir = (anterior + paso).min(ultimo);
            let mejor = |lugares: &mut dyn Iterator<Item = usize>, salto: usize| {
                lugares
                    .map(|d| (parecido(d, seguir, salto), d))
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .map_or(desde, |m| m.1)
            };
            // Primero a saltos y luego alrededor de lo mejor.
            let cerca = mejor(&mut (desde..=hasta).step_by(4), 4);
            mejor(&mut (cerca.saturating_sub(3).max(desde)..=(cerca + 3).min(hasta)), 1)
        };
        let inicio = k * paso;
        for (i, (s, v)) in salida[inicio..inicio + trozo].iter_mut().zip(&ventana).enumerate() {
            // El primer medio trozo no tiene con quién solaparse.
            let peso = if k == 0 && i < paso { 1.0 } else { *v };
            *s += muestras[donde + i] * peso;
        }
        anterior = donde;
    }
    salida.truncate(largo);
    salida
}

/// Un nombre que no pise nada: `prefijo_<fecha>[_n].ext`.
pub fn nombre_libre(carpeta: &Path, prefijo: &str, extension: &str) -> PathBuf {
    let (a, m, d, h, mi, s) = hora_local();
    let base = format!("{prefijo}_{a:04}{m:02}{d:02}_{h:02}{mi:02}{s:02}");
    std::iter::once(carpeta.join(format!("{base}.{extension}")))
        .chain((2..).map(|n| carpeta.join(format!("{base}_{n}.{extension}"))))
        .find(|r| !r.exists())
        .unwrap_or_else(|| carpeta.join(format!("{base}.{extension}")))
}

/// La fecha y la hora del reloj de la persona.
#[cfg(windows)]
fn hora_local() -> (u64, u64, u64, u64, u64, u64) {
    // SAFETY: no recibe nada; solo devuelve la hora.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let n = u64::from;
    (n(t.wYear), n(t.wMonth), n(t.wDay), n(t.wHour), n(t.wMinute), n(t.wSecond))
}

#[cfg(unix)]
fn hora_local() -> (u64, u64, u64, u64, u64, u64) {
    let ahora = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
    let segundos = ahora as libc::time_t;
    // SAFETY: `tm` es una estructura de C que admite ceros, y `localtime_r`
    // solo escribe en ella.
    let (hecho, t) = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        let hecho = !libc::localtime_r(&segundos, &mut t).is_null();
        (hecho, t)
    };
    if !hecho {
        return fecha(ahora);
    }
    let n = |v: libc::c_int| u64::try_from(v).unwrap_or(0);
    (
        n(t.tm_year) + 1900,
        n(t.tm_mon) + 1,
        n(t.tm_mday),
        n(t.tm_hour),
        n(t.tm_min),
        n(t.tm_sec),
    )
}

#[cfg(not(any(windows, unix)))]
fn hora_local() -> (u64, u64, u64, u64, u64, u64) {
    fecha(std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs()))
}

/// Fecha y hora UTC a partir de segundos desde 1970.
pub fn fecha(segundos: u64) -> (u64, u64, u64, u64, u64, u64) {
    let dias = segundos / 86_400 + 719_468;
    let era = dias / 146_097;
    let doe = dias % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let a = yoe + era * 400 + u64::from(m <= 2);
    let r = segundos % 86_400;
    (a, m, d, r / 3600, r / 60 % 60, r % 60)
}

/// Mueve un archivo terminado (misma unidad: la carpeta de datos).
pub fn mover(desde: &Path, hacia: &Path) -> Resultado<()> {
    if let Some(p) = hacia.parent() {
        std::fs::create_dir_all(p)?;
    }
    if std::fs::rename(desde, hacia).is_err() {
        std::fs::copy(desde, hacia)?;
        std::fs::remove_file(desde)?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn wav_ida_y_vuelta_y_fechas() {
        let d = crate::pruebas::carpeta("wav ñ");
        let r = d.join("a.wav");
        escribir_wav(&r, &[0.0, 0.5, -0.5, 1.0], 24000).unwrap();
        let (m, f) = leer_wav(&r).unwrap();
        assert_eq!((m.len(), f), (4, 24000));
        assert!((m[1] - 0.5).abs() < 0.001);
        assert_eq!(fecha(1_798_000_000), (2026, 12, 23, 4, 26, 40));
        assert_eq!(leer_duracion("00:01:02.50, start: 0"), Some(62.5));
    }

    #[test]
    fn remuestrea_sin_cambiar_el_tono() {
        let seno = |hz: f32, f: u32, n: usize| -> Vec<f32> {
            (0..n).map(|i| 0.5 * (std::f32::consts::TAU * hz * i as f32 / f as f32).sin()).collect()
        };
        for (de, a) in [(24_000, 44_100), (44_100, 24_000)] {
            let r = remuestrear(&seno(440.0, de, de as usize), de, a);
            assert_eq!(r.len(), a as usize);
            let ideal = seno(440.0, a, a as usize);
            let peor = r[200..r.len() - 200].iter().zip(&ideal[200..]).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
            assert!(peor < 0.01, "{de} a {a}: {peor}");
        }
        assert!(remuestrear(&[], 24_000, 44_100).is_empty());
        assert_eq!(remuestrear(&[0.1, 0.2], 24_000, 24_000), [0.1, 0.2]);
    }

    #[test]
    fn velocidad_sin_cambiar_el_tono() {
        let seno: Vec<f32> = (0..48_000)
            .map(|i| 0.5 * (std::f32::consts::TAU * 220.0 * i as f32 / 24_000.0).sin())
            .collect();
        for velocidad in [0.5, 0.8, 1.5, 2.0] {
            let r = cambiar_velocidad(&seno, 24_000, velocidad);
            assert_eq!(r.len(), (48_000.0 / f64::from(velocidad)).round() as usize);
            // Lejos del final, donde ya no queda audio del que tomar.
            let medio = &r[1000..r.len() - 1000];
            let subidas = medio.windows(2).filter(|v| v[0] < 0.0 && v[1] >= 0.0).count();
            let hz = subidas as f32 * 24_000.0 / medio.len() as f32;
            assert!((hz - 220.0).abs() < 3.0, "{velocidad}: {hz} Hz");
            let potencia = medio.iter().map(|x| x * x).sum::<f32>() / medio.len() as f32;
            assert!((potencia.sqrt() - 0.354).abs() < 0.03, "{velocidad}: {}", potencia.sqrt());
            // Sin saltos: la pendiente de un seno de 220 Hz no pasa de 0.03.
            assert!(medio.windows(2).all(|v| (v[1] - v[0]).abs() < 0.05), "{velocidad}");
        }
        assert_eq!(cambiar_velocidad(&seno, 24_000, 1.0), seno);
        assert_eq!(cambiar_velocidad(&seno[..100], 24_000, 2.0), seno[..100]);
        assert!(cambiar_velocidad(&[], 24_000, 0.5).is_empty());
    }
}
