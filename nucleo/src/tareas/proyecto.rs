//! Narrar los párrafos de un proyecto y unirlos en un solo audio.

use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::voz::{carpeta_modelo, preparar, resolver, trozos, DelModelo, Grupo, Pedido};
use super::{clonar, pocket, resultado, Entorno};
use crate::args;
use crate::medios::{
    cabecera_wav, escribir_cabecera, escribir_wav, ffmpeg, leer_wav, mover, nombre_libre, remuestrear,
};
use crate::motores::Temporal;
use crate::proyectos::{
    es_clonada, estado, leer, poner_audio, Audio, EstadoParrafo, Ocupado, Parrafo,
};
use crate::trabajos::{Contexto, ResultadoTrabajo};
use crate::{Error, Resultado};

/// Un párrafo tal como estaba justo antes de narrarlo.
struct Foto {
    /// Su posición en el documento, desde 1.
    numero: usize,
    parrafo: Parrafo,
    idioma: String,
}

/// Cuántos van de cuántos.
struct Avance {
    hechos: usize,
    total: usize,
}

impl Avance {
    fn avisar(&self, ctx: &Contexto, en_curso: usize) {
        ctx.progreso(
            Some(self.hechos as f32 / self.total.max(1) as f32),
            format!("Párrafo {en_curso} de {}", self.total),
        );
    }
}

struct Generacion<'a> {
    env: &'a Entorno,
    id: &'a str,
    ctx: &'a Contexto,
    temporal: Temporal,
    /// Sin lista pedida, lo que ya esté listo no se repite.
    solo_pendientes: bool,
    avance: Avance,
}

impl Generacion<'_> {
    /// `None` si ya no hay nada que hacer con ese párrafo.
    fn foto(&self, parrafo: &str) -> Resultado<Option<Foto>> {
        let p = leer(&self.env.rutas, self.id)?;
        let Some(i) = p.parrafos.iter().position(|x| x.id == parrafo) else {
            return Ok(None);
        };
        let x = &p.parrafos[i];
        let sobra = match estado(x, &p.idioma) {
            EstadoParrafo::Vacio => true,
            EstadoParrafo::Listo => self.solo_pendientes,
            _ => false,
        };
        Ok((!sobra).then(|| Foto {
            numero: i + 1,
            parrafo: x.clone(),
            idioma: p.idioma,
        }))
    }

    fn salida(&self) -> PathBuf {
        self.temporal.ruta().join("parrafo.wav")
    }

    /// Guarda el WAV recién hecho y avisa, en ese orden.
    fn guardar(&mut self, foto: Foto, modelo_id: &str) -> Resultado<()> {
        let hecho = self.salida();
        clonar::comprobar_audio(&hecho)?;
        let x = foto.parrafo;
        let audio = Audio {
            ruta: PathBuf::new(),
            segundos: cabecera_wav(&hecho)?.segundos(),
            texto: x.texto.trim().to_string(),
            voz: x.voz,
            velocidad: x.velocidad,
            idioma: foto.idioma,
            modelo_id: modelo_id.to_string(),
        };
        poner_audio(&self.env.rutas, self.id, &x.id, &hecho, audio)?;
        self.avance.hechos += 1;
        self.avance.avisar(self.ctx, self.avance.hechos);
        Ok(())
    }

    async fn con_voz_del_modelo(&mut self, foto: Foto) -> Resultado<()> {
        let env = self.env;
        let voz = resolver(env, &foto.parrafo.voz, &foto.idioma);
        let lista = preparar(env, voz, &foto.idioma, None)?;
        self.avance.avisar(self.ctx, self.avance.hechos + 1);
        match &lista {
            DelModelo::Pocket(lista) => {
                let (texto, velocidad) = (&foto.parrafo.texto, foto.parrafo.velocidad);
                pocket::narrar(env, lista, texto, velocidad, &self.salida(), self.ctx, &mut |_, _| {})
                    .await?;
            }
            DelModelo::Supertonic { sid, modelo } => {
                let pedido = Pedido {
                    modelo: carpeta_modelo(&env.rutas, modelo)?,
                    idioma: foto.idioma.clone(),
                    sid: *sid,
                    velocidad: foto.parrafo.velocidad,
                    pasos: 8,
                    grupos: vec![Grupo {
                        partes: trozos(&foto.parrafo.texto, 260),
                        salida: self.salida(),
                    }],
                };
                env.voz
                    .sintetizar(&pedido, &env.rutas, self.ctx, &mut |_, _| {})
                    .await?;
            }
        }
        self.guardar(foto, lista.modelo_id())
    }
}

/// Narra los párrafos pedidos o, sin lista, los que faltan o cambiaron. Cada uno
/// se guarda en cuanto termina.
pub async fn generar(
    env: Entorno,
    ocupado: Ocupado,
    pedidos: Option<Vec<String>>,
    ctx: Contexto,
) -> Resultado<ResultadoTrabajo> {
    let id = ocupado.id();
    let p = leer(&env.rutas, id)?;
    let elegidos: Vec<&Parrafo> = p
        .parrafos
        .iter()
        .filter(|x| match (&pedidos, estado(x, &p.idioma)) {
            (_, EstadoParrafo::Vacio) => false,
            (Some(ids), _) => ids.contains(&x.id),
            (None, e) => e != EstadoParrafo::Listo,
        })
        .collect();
    // Que falte una IA se dice antes de empezar.
    for x in elegidos.iter().filter(|x| !es_clonada(&x.voz)) {
        preparar(&env, resolver(&env, &x.voz, &p.idioma), &p.idioma, None)?;
    }
    let mut clonado = None;
    if elegidos.iter().any(|x| es_clonada(&x.voz)) {
        clonado = Some(clonar::modelo_de_clonar(&env, None)?.id.clone());
    }

    let mut g = Generacion {
        env: &env,
        id,
        ctx: &ctx,
        temporal: Temporal::nueva(&env.rutas)?,
        solo_pendientes: pedidos.is_none(),
        avance: Avance {
            hechos: 0,
            total: elegidos.len(),
        },
    };
    let mut avisos = Vec::new();
    // Primero las voces del modelo, en orden: su proceso sigue abierto.
    let mut clonadas = Vec::new();
    for x in &elegidos {
        if ctx.cancelado() {
            return Err(Error::Cancelado);
        }
        match g.foto(&x.id)? {
            Some(f) if es_clonada(&f.parrafo.voz) => clonadas.push(x.id.clone()),
            Some(f) => g.con_voz_del_modelo(f).await?,
            None => {}
        }
    }
    // Luego las clonadas, voz por voz, para cargar el motor una sola vez.
    while !clonadas.is_empty() {
        let mut voz = None;
        let mut grupo = Vec::new();
        let mut despues = Vec::new();
        for parrafo in std::mem::take(&mut clonadas) {
            let Some(f) = g.foto(&parrafo)? else { continue };
            if *voz.get_or_insert_with(|| f.parrafo.voz.clone()) == f.parrafo.voz {
                grupo.push(parrafo);
            } else {
                despues.push(parrafo);
            }
        }
        clonadas = despues;
        let Some(voz) = voz else { break };
        // Ahora es del modelo: se cambió mientras se generaba lo anterior.
        if !es_clonada(&voz) {
            for parrafo in grupo {
                if let Some(f) = g.foto(&parrafo)? {
                    g.con_voz_del_modelo(f).await?;
                }
            }
            continue;
        }
        let numero = g.foto(&grupo[0])?.map_or(0, |f| f.numero);
        let guardada = clonar::leer_voz(&env.rutas, &voz)
            .map_err(|e| Error::nuevo(format!("Párrafo {numero}: {e}")))?;
        let modelo_id = match &clonado {
            Some(m) => m.clone(),
            None => clonar::modelo_de_clonar(&env, None)?.id.clone(),
        };
        let narrador = clonar::Narrador::abrir(&env, Some(&modelo_id), &guardada, &ctx).await?;
        for parrafo in grupo {
            if ctx.cancelado() {
                return Err(Error::Cancelado);
            }
            let Some(f) = g.foto(&parrafo)? else { continue };
            if f.parrafo.voz != voz {
                clonadas.push(parrafo);
                continue;
            }
            g.avance.avisar(&ctx, g.avance.hechos + 1);
            narrador
                .narrar(f.parrafo.texto.trim(), &g.salida(), &f.idioma, &ctx)
                .await?;
            g.guardar(f, &modelo_id)?;
        }
        avisos.extend(narrador.cerrar().await);
    }

    let mut datos = serde_json::Map::new();
    datos.insert("proyecto".into(), id.into());
    if clonado.is_some() {
        datos.insert("clonada".into(), true.into());
    }
    Ok(resultado(Vec::new(), None, datos, avisos))
}

// ---------- exportar ----------

/// Nombres que Windows se reserva, con cualquier extensión.
fn reservado(nombre: &str) -> bool {
    let tronco = nombre.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    matches!(tronco.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|p| {
            tronco
                .strip_prefix(p)
                .is_some_and(|n| matches!(n.as_bytes(), [b'0'..=b'9']))
        })
}

/// El nombre del proyecto como nombre de archivo válido.
fn sanear(nombre: &str) -> String {
    let limpio: String = nombre
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c })
        .collect();
    let junto = limpio.split_whitespace().collect::<Vec<_>>().join(" ");
    let corto: String = junto.chars().take(60).collect();
    let corto = corto.trim_end_matches(['.', ' ']);
    if corto.is_empty() {
        "proyecto".to_string()
    } else if reservado(corto) {
        format!("_{corto}")
    } else {
        corto.to_string()
    }
}

/// Une WAV de la misma frecuencia con `pausa` segundos de silencio entre ellos,
/// leyendo por partes.
fn unir(partes: &[PathBuf], pausa: f64, destino: &Path, ctx: &Contexto) -> Resultado<()> {
    let cabeceras = partes
        .iter()
        .map(|p| cabecera_wav(p))
        .collect::<Resultado<Vec<_>>>()?;
    let frecuencia = cabeceras.first().map_or(44_100, |c| c.frecuencia);
    let silencio = (pausa * f64::from(frecuencia)).round() as u64 * 2;
    let total = cabeceras.iter().map(|c| c.muestras() * 2).sum::<u64>()
        + silencio * partes.len().saturating_sub(1) as u64;
    let total = u32::try_from(total)
        .ok()
        .filter(|t| *t <= u32::MAX - 36)
        .ok_or_else(|| Error::nuevo("El audio es demasiado largo para un WAV."))?;
    let mut salida = BufWriter::new(File::create(destino)?);
    escribir_cabecera(&mut salida, total, frecuencia)?;
    let mut bloque = vec![0; 64 * 1024];
    let ceros = vec![0; 64 * 1024];
    for (i, (ruta, c)) in partes.iter().zip(&cabeceras).enumerate() {
        ctx.progreso(
            Some(0.3 + 0.5 * i as f32 / partes.len() as f32),
            format!("Uniendo párrafo {} de {}", i + 1, partes.len()),
        );
        if i > 0 {
            let mut faltan = silencio;
            while faltan > 0 {
                let n = faltan.min(ceros.len() as u64);
                salida.write_all(&ceros[..n as usize])?;
                faltan -= n;
            }
        }
        // De cada muestra, solo el primer canal.
        let paso = 2 * usize::from(c.canales);
        let tamano = bloque.len() / paso * paso;
        let mut entrada = File::open(ruta)?;
        entrada.seek(SeekFrom::Start(c.inicio))?;
        let mut faltan = c.muestras() * paso as u64;
        while faltan > 0 {
            if ctx.cancelado() {
                return Err(Error::Cancelado);
            }
            let n = faltan.min(tamano as u64) as usize;
            entrada.read_exact(&mut bloque[..n])?;
            for muestra in bloque[..n].chunks_exact(paso) {
                salida.write_all(&muestra[..2])?;
            }
            faltan -= n as u64;
        }
        if ctx.cancelado() {
            return Err(Error::Cancelado);
        }
    }
    salida.flush()?;
    Ok(())
}

/// Une todos los párrafos en un WAV o un MP3 en `salidas/proyectos/`.
pub async fn exportar(
    env: Entorno,
    ocupado: Ocupado,
    formato: String,
    ctx: Contexto,
) -> Resultado<ResultadoTrabajo> {
    let mp3 = match formato.as_str() {
        "wav" => false,
        "mp3" => true,
        _ => return Err(Error::nuevo("Solo se puede exportar en WAV o en MP3.")),
    };
    let id = ocupado.id();
    let p = leer(&env.rutas, id)?;
    let mut audios = Vec::new();
    let mut faltan = 0;
    for x in &p.parrafos {
        match (estado(x, &p.idioma), &x.audio) {
            (EstadoParrafo::Vacio, _) => {}
            (EstadoParrafo::Listo, Some(a)) => audios.push(a),
            _ => faltan += 1,
        }
    }
    match faltan {
        0 => {}
        1 => return Err(Error::nuevo("Falta 1 párrafo por generar.")),
        n => return Err(Error::nuevo(format!("Faltan {n} párrafos por generar."))),
    }
    if audios.is_empty() {
        return Err(Error::nuevo("El proyecto no tiene texto que exportar."));
    }
    let clonada = audios.iter().any(|a| es_clonada(&a.voz));

    let frecuencias = audios
        .iter()
        .map(|a| Ok(cabecera_wav(&a.ruta)?.frecuencia))
        .collect::<Resultado<Vec<_>>>()?;
    // Cada motor tiene su frecuencia: se iguala a la mayor.
    let comun = frecuencias.iter().copied().max().unwrap_or(44_100);
    let programa = mp3.then(|| env.ffmpeg()).transpose()?;
    let temporal = Temporal::nueva(&env.rutas)?;
    let mut partes: Vec<PathBuf> = audios.iter().map(|a| a.ruta.clone()).collect();
    for i in 0..partes.len() {
        if frecuencias[i] == comun {
            continue;
        }
        if ctx.cancelado() {
            return Err(Error::Cancelado);
        }
        ctx.progreso(
            Some(0.3 * i as f32 / partes.len() as f32),
            format!("Preparando párrafo {} de {}", i + 1, partes.len()),
        );
        let igualado = temporal.ruta().join(format!("{i}.wav"));
        let (origen, destino) = (partes[i].clone(), igualado.clone());
        tokio::task::spawn_blocking(move || {
            let (muestras, de) = leer_wav(&origen)?;
            escribir_wav(&destino, &remuestrear(&muestras, de, comun), comun)
        })
        .await
        .map_err(|_| Error::nuevo("No se pudo unir el audio."))??;
        partes[i] = igualado;
    }

    let junto = temporal.ruta().join("junto.wav");
    let (pausa, a_junto, aviso) = (p.pausa.clamp(0.0, 3.0), junto.clone(), ctx.clone());
    // Puede ser más de 1 GB: fuera de los hilos del resto de la app.
    tokio::task::spawn_blocking(move || unir(&partes, pausa, &a_junto, &aviso))
        .await
        .map_err(|_| Error::nuevo("No se pudo unir el audio."))??;

    let (provisional, extension) = if let Some(programa) = programa.as_deref() {
        ctx.progreso(Some(0.85), "Convirtiendo a MP3…");
        let salida = temporal.ruta().join("proyecto.mp3");
        ffmpeg(
            programa,
            &args!["-i", &junto, "-vn", "-ar", "44100", "-c:a", "libmp3lame", "-b:a", "192k", &salida],
            &env.rutas,
            &ctx,
        )
        .await?;
        (salida, "mp3")
    } else {
        (junto, "wav")
    };
    let mut prefijo = sanear(&p.nombre);
    if clonada {
        prefijo = format!("{}_{prefijo}", clonar::PREFIJO);
    }
    let destino = nombre_libre(&env.rutas.salida("proyectos"), &prefijo, extension);
    mover(&provisional, &destino)?;
    let mut datos = serde_json::Map::new();
    datos.insert("proyecto".into(), id.into());
    if clonada {
        datos.insert("clonada".into(), true.into());
    }
    Ok(resultado(vec![destino], None, datos, Vec::new()))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::medios::{escribir_wav, leer_wav};

    #[test]
    fn une_con_la_pausa_exacta() {
        let d = crate::pruebas::carpeta("unir ñ");
        let (a, b, junto) = (d.join("a.wav"), d.join("b.wav"), d.join("junto.wav"));
        escribir_wav(&a, &[0.5; 1000], 8000).unwrap();
        escribir_wav(&b, &[-0.5; 500], 8000).unwrap();
        let partes = [a.clone(), b];
        unir(&partes, 0.6, &junto, &Contexto::suelto()).unwrap();
        let (m, f) = leer_wav(&junto).unwrap();
        assert_eq!((m.len(), f), (1000 + 4800 + 500, 8000));
        assert!(m[999] > 0.4 && m[1000] == 0.0 && m[5799] == 0.0 && m[5800] < -0.4);
        unir(&partes[..1], 3.0, &junto, &Contexto::suelto()).unwrap();
        assert_eq!(leer_wav(&junto).unwrap().0.len(), 1000);

        let ctx = Contexto::suelto();
        ctx.token().cancel();
        assert_eq!(unir(&partes, 0.6, &junto, &ctx), Err(Error::Cancelado));
    }

    #[test]
    fn nombres_para_windows() {
        assert_eq!(sanear("Capítulo 1: ¿«Qué»? / \\ * | < > \""), "Capítulo 1 ¿«Qué»");
        assert_eq!(sanear("  fin... . "), "fin");
        assert_eq!(sanear("a\tb\nc"), "a b c");
        for reservado in ["CON", "nul", "Com1", "LPT9", "con.txt", "aux .x"] {
            assert_eq!(sanear(reservado), format!("_{reservado}"), "{reservado}");
        }
        assert_eq!(sanear("Contar"), "Contar");
        assert_eq!(sanear(" ../.. "), "proyecto");
        assert_eq!(sanear(&"ñ".repeat(300)).chars().count(), 60);
    }
}
