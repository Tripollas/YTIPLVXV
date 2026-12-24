//! Filtro de palabras configurable desde el panel de administración.
//!
//! Vive en memoria (la comprobación no toca la base de datos) y se recarga
//! al arrancar y tras cada cambio hecho desde el panel. La comparación es de
//! subcadena insensible a mayúsculas.
//!
//! Anti-evasión por diseño: cuando un contenido coincide, el servidor
//! responde con un error interno GENÉRICO, idéntico al de un fallo real.
//! El usuario no puede saber qué palabra lo activó — ni que existe un
//! filtro — probando variaciones.

use sqlx::postgres::PgPool;
use std::sync::Mutex;

#[derive(Default)]
pub struct WordFilter(Mutex<Vec<String>>);

impl WordFilter {
    /// Carga (o recarga) la lista de palabras desde la base de datos.
    ///
    /// La consulta va ANTES del candado: MutexGuard no es Send y
    /// sostenerlo a través de un `await` rompería el trait Handler.
    pub async fn load(&self, pool: &PgPool) {
        let rows: Vec<(String,)> = sqlx::query_as("SELECT word FROM word_filter ORDER BY word")
            .fetch_all(pool)
            .await
            .unwrap_or_default();
        let words: Vec<String> = rows.into_iter().map(|(w,)| w).collect();
        *self.0.lock().unwrap() = words;
    }

    /// `true` si el contenido contiene alguna palabra del filtro.
    pub fn is_blocked(&self, content: &str) -> bool {
        let words = self.0.lock().unwrap();
        if words.is_empty() {
            return false;
        }
        let hay = content.to_lowercase();
        words.iter().any(|w| hay.contains(w.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_coincidencia_es_de_subcadena_y_sensible_a_caso() {
        let f = WordFilter(Mutex::new(vec!["palabramala".to_string()]));
        assert!(f.is_blocked("Esto contiene PalabraMala en medio"));
        assert!(f.is_blocked("  PALABRAMALA  "));
        assert!(!f.is_blocked("palab ra mala con espacio"));
        assert!(!f.is_blocked("texto limpio"));
    }

    #[test]
    fn la_lista_vacia_no_bloquea_nada() {
        let f = WordFilter::default();
        assert!(!f.is_blocked("cualquier cosa"));
    }
}
