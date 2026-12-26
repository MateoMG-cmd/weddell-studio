//! Muestra corta de cada voz para escucharla antes de usarla. La de una voz del
//! modelo se genera una vez y se guarda; la de una clonada es su audio.

use std::path::PathBuf;

use serde::Deserialize;

use super::voz::{carpeta_modelo, es_clonada, preparar, resolver, DelModelo, Grupo, Pedido};
use super::{clonar, pocket, Entorno};
use crate::medios::mover;
use crate::motores::Temporal;
use crate::trabajos::Contexto;
use crate::{Error, Resultado};

#[derive(Debug, Clone, Deserialize)]
pub struct PeticionMuestra {
    pub voz: String,
    #[serde(default)]
    pub idioma: Option<String>,
    #[serde(default)]
    pub modelo_id: Option<String>,
}

/// La frase de presentación de cada idioma, de unos 3 a 5 segundos.
pub fn frase(idioma: &str) -> Option<&'static str> {
    Some(match idioma {
        "es" => "Hola, así sueno. Puedo leer tus textos con calma y claridad.",
        "en" => "Hello, this is how I sound. I can read your texts clearly.",
        "pt" => "Olá, é assim que eu soo. Posso ler os seus textos com clareza.",
        "fr" => "Bonjour, voici ma voix. Je peux lire vos textes avec clarté.",
        "de" => "Hallo, so klinge ich. Ich kann deine Texte klar vorlesen.",
        "it" => "Ciao, questa è la mia voce. Posso leggere i tuoi testi con calma.",
        "ja" => "こんにちは、これが私の声です。文章をはっきり読みます。",
        "ko" => "안녕하세요, 제 목소리입니다. 글을 또렷하게 읽어 드려요.",
        "ru" => "Здравствуйте, это мой голос. Я читаю ваши тексты.",
        "ar" => "مرحبًا، هذا صوتي. يمكنني قراءة نصوصك بوضوح.",
        "hi" => "नमस्ते, यह मेरी आवाज़ है। आपके लेख साफ़ सुनाई देंगे।",
        "tr" => "Merhaba, sesim böyle. Metinlerinizi net okurum.",
        "nl" => "Hallo, zo klink ik. Ik kan je teksten rustig en duidelijk voorlezen.",
        "pl" => "Cześć, tak brzmi mój głos. Mogę wyraźnie czytać twoje teksty.",
        "bg" => "Здравейте, това е гласът ми. Чета текстовете ви.",
        "cs" => "Ahoj, takhle zním. Vaše texty čtu zřetelně.",
        "da" => "Hej, sådan lyder jeg. Jeg kan læse dine tekster roligt og tydeligt.",
        "el" => "Γεια σας, έτσι ακούγομαι. Διαβάζω τα κείμενά σας.",
        "et" => "Tere, see on minu hääl. Loen teie tekste selgelt.",
        "fi" => "Hei, tältä kuulostan. Luen tekstisi selkeästi.",
        "hr" => "Bok, ovako zvučim. Jasno čitam tvoje tekstove.",
        "hu" => "Szia, így hangzom. Felolvasom a szövegeidet.",
        "id" => "Halo, ini suara saya. Saya bisa membaca teks Anda.",
        "lt" => "Sveiki, tai mano balsas. Skaitau jūsų tekstus.",
        "lv" => "Sveiki, tā skan mana balss. Lasu jūsu tekstus.",
        "ro" => "Bună, așa sună vocea mea. Pot citi textele tale clar și calm.",
        "sk" => "Ahoj, takto znie môj hlas. Čítam vaše texty.",
        "sl" => "Živjo, tako zvenim. Berem tvoja besedila.",
        "sv" => "Hej, så här låter jag. Jag kan läsa dina texter.",
        "uk" => "Вітаю, це мій голос. Я читаю ваші тексти.",
        "vi" => "Xin chào, đây là giọng của tôi. Tôi đọc văn bản rất rõ.",
        _ => return None,
    })
}

/// La ruta del WAV que presenta esa voz.
pub async fn muestra(env: &Entorno, p: PeticionMuestra) -> Resultado<PathBuf> {
    // Lo que no es una voz de un modelo es una voz guardada por el usuario.
    if es_clonada(&p.voz) {
        return clonar::audio_de(&env.rutas, &p.voz);
    }
    let idioma = p.idioma.filter(|i| !i.is_empty()).unwrap_or_else(|| "es".to_string());
    let voz = resolver(env, &p.voz, &idioma);
    let lista = preparar(env, voz, &idioma, p.modelo_id.as_deref())?;
    let Some(frase) = frase(&idioma) else {
        return Err(Error::nuevo("Esa voz no habla ese idioma. Elige otro."));
    };
    // `voz` ya pasó por `preparar`: no puede salirse de la carpeta.
    let destino = env
        .rutas
        .base()
        .join("muestras")
        .join(format!("{}-{voz}-{idioma}.wav", lista.modelo_id()));
    if destino.is_file() {
        return Ok(destino);
    }
    let temporal = Temporal::nueva(&env.rutas)?;
    let provisional = temporal.ruta().join("muestra.wav");
    let ctx = Contexto::suelto();
    match &lista {
        DelModelo::Pocket(lista) => {
            pocket::narrar(env, lista, frase, 1.0, &provisional, &ctx, &mut |_, _| {}).await?;
        }
        DelModelo::Supertonic { sid, modelo } => {
            let pedido = Pedido {
                modelo: carpeta_modelo(&env.rutas, modelo)?,
                idioma: idioma.clone(),
                sid: *sid,
                velocidad: 1.0,
                pasos: 8,
                grupos: vec![Grupo {
                    partes: vec![frase.to_string()],
                    salida: provisional.clone(),
                }],
            };
            env.voz
                .sintetizar(&pedido, &env.rutas, &ctx, &mut |_, _| {})
                .await?;
        }
    }
    // Otra petición pudo terminarla antes, y quizá ya esté sonando.
    if !destino.is_file() {
        mover(&provisional, &destino)?;
    }
    Ok(destino)
}
