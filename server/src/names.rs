//! Generación y validación de identidades anónimas (FUN IDENTITY R1).
//!
//! Nombres: Anónimo-<Adjetivo>-<Animal>-<n> generados íntegramente en el
//! servidor. Los nombres personalizados se filtran contra una lista básica de
//! palabras ofensivas y contra nombres reservados para impedir suplantación.

use rand::Rng;

pub const ADJECTIVES: &[&str] = &[
    "Valiente",
    "Curioso",
    "Dormido",
    "Caótico",
    "Rápido",
    "Tímido",
    "Feliz",
    "Torpe",
    "Listo",
    "Raro",
    "Sereno",
    "Burlón",
    "Tranquilo",
    "Inquieto",
    "Fugaz",
    "Terco",
    "Astuto",
    "Salvaje",
    "Brillante",
    "Despierto",
    "Hambriento",
    "Nervioso",
    "Ocioso",
    "Pícaro",
    "Rebelde",
    "Silencioso",
    "Veloz",
    "Suave",
    "Áspero",
    "Luminoso",
    "Sombrío",
    "Distraído",
    "Entusiasta",
    "Galante",
    "Honesto",
    "Amable",
    "Grumpy",
    "Majadero",
    "Chispa",
    "Resbaloso",
];

pub const ANIMALS: &[&str] = &[
    "Loro",
    "Gato",
    "Pato",
    "Mapache",
    "Zorro",
    "Búho",
    "Lobo",
    "Oso",
    "Foca",
    "Pulpo",
    "Tiburón",
    "Cóndor",
    "Pingüino",
    "Camello",
    "Conejo",
    "Tortuga",
    "Erizo",
    "Nutria",
    "Pantera",
    "Tigre",
    "Jaguar",
    "Lince",
    "Perro",
    "Vaca",
    "Cabra",
    "Cerdo",
    "Gallina",
    "Ardilla",
    "Hormiga",
    "Abeja",
    "Serpiente",
    "Rana",
    "Sapo",
    "Águila",
    "Paloma",
    "Jirafa",
    "Canguro",
    "Koala",
    "Panda",
    "Comadreja",
];

/// Palabras no permitidas en nombres personalizados (lista básica ES/EN).
pub const BANNED_WORDS: &[&str] = &[
    "puta",
    "mierda",
    "cabron",
    "coño",
    "chucha",
    "verga",
    "pene",
    "vagina",
    "zorra",
    "joder",
    "gilipollas",
    "pendejo",
    "maricon",
    "fuck",
    "shit",
    "bitch",
    "asshole",
    "cunt",
    "nazi",
    "hitler",
    "pedofilo",
    "pederasta",
    "violador",
    "racista",
    "faggot",
    "culo",
    "tetas",
    "nalgas",
    "cocaina",
    "viagra",
];

/// Nombres reservados para impedir suplantación de FUN FUN o de su equipo.
pub const RESERVED_NAMES: &[&str] = &[
    "funfun",
    "funacion",
    "admin",
    "administrador",
    "moderador",
    "mod",
    "soporte",
    "sistema",
    "oficial",
    "staff",
    "root",
    "anonimo",
    "anonymous",
    "web",
    "api",
];

/// Genera un nombre público del tipo Anónimo-Valiente-Loro-7.
pub fn generate() -> String {
    let mut rng = rand::thread_rng();
    let adj = ADJECTIVES[rng.gen_range(0..ADJECTIVES.len())];
    let animal = ANIMALS[rng.gen_range(0..ANIMALS.len())];
    let n = rng.gen_range(1..=99);
    format!("Anónimo-{adj}-{animal}-{n}")
}

/// Normaliza a minúsculas y quita acentos para las comparaciones.
fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// Un nombre personalizado no puede imitar identidades generadas ni contener
/// palabras ofensivas o reservadas.
pub fn is_clean_custom_name(name: &str) -> bool {
    let n = normalize(name);
    if n.starts_with("anonimo") || n.contains("anonimo-") {
        return false;
    }
    let flat: String = n
        .chars()
        .filter(|c| !matches!(c, '-' | '_' | ' ' | '.' | ','))
        .collect();
    for word in BANNED_WORDS.iter().chain(RESERVED_NAMES.iter()) {
        let w: String = normalize(word)
            .chars()
            .filter(|c| !matches!(c, '-' | ' ' | '.'))
            .collect();
        if flat.contains(&w) {
            return false;
        }
    }
    true
}
