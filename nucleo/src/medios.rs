//! Audio en WAV y llamadas a ffmpeg.

use std::ffi::OsString;
use std::io::{Read, Write};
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

/// Escribe un WAV mono de 16 bits.
pub fn escribir_wav(ruta: &Path, muestras: &[f32], frecuencia: u32) -> Resultado<()> {
    let datos = u32::try_from(muestras.len() * 2)
        .map_err(|_| Error::nuevo("El audio es demasiado largo para un WAV."))?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(ruta)?);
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
}
