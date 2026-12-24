//! Limitador de peticiones por ventana deslizante en memoria.
//!
//! Protege contra spam y saturación sin almacenar nada en la base de datos ni
//! exponer IPs. En un despliegue multi-instancia convendría migrar a Redis
//! (documentado como limitación en docs/SECURITY.md).
//!
//! Propiedades:
//! - Ventana deslizante real: los cupos se liberan al caducar los eventos.
//! - El reloj es inyectable (`check_at`) para pruebas deterministas.
//! - Limpieza periódica: las claves muertas no acumulan memoria para siempre.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Ventana máxima usada en el servidor (24 h): define el horizonte de limpieza.
const MAX_WINDOW: Duration = Duration::from_secs(86_400);

/// Umbral de claves vivas para ejecutar la limpieza de entradas expiradas.
const CLEANUP_THRESHOLD: usize = 8192;

#[derive(Default)]
pub struct Limiter(Mutex<HashMap<String, VecDeque<Instant>>>);

impl Limiter {
    /// Devuelve `true` si la operación está permitida dentro de `window`
    /// (máximo `max` eventos por ventana y clave).
    pub fn check(&self, key: &str, max: u32, window: Duration) -> bool {
        self.check_at(key, max, window, Instant::now())
    }

    /// Variante con reloj inyectado: determinista para pruebas.
    pub fn check_at(&self, key: &str, max: u32, window: Duration, now: Instant) -> bool {
        let mut map = self.0.lock().unwrap();

        let queue = map.entry(key.to_string()).or_default();
        while let Some(front) = queue.front() {
            if now.duration_since(*front) > window {
                queue.pop_front();
            } else {
                break;
            }
        }

        let allowed = queue.len() < max as usize;
        if allowed {
            queue.push_back(now);
        }

        // Limpieza ligera de claves muertas para no crecer indefinidamente:
        // expulsa entradas más viejas que la ventana máxima y borra claves
        // que quedan vacías (atacantes que rotan claves para agotar memoria).
        if map.len() > CLEANUP_THRESHOLD {
            Self::cleanup(&mut map, now);
        }

        allowed
    }

    /// Expulsa claves cuyas entradas son todas más viejas que [MAX_WINDOW].
    fn cleanup(map: &mut HashMap<String, VecDeque<Instant>>, now: Instant) {
        let Some(cutoff) = now.checked_sub(MAX_WINDOW) else {
            return;
        };
        map.retain(|_, queue| {
            while let Some(front) = queue.front() {
                if *front < cutoff {
                    queue.pop_front();
                } else {
                    break;
                }
            }
            !queue.is_empty()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respeta_el_maximo_por_ventana() {
        let lim = Limiter::default();
        let now = Instant::now();
        assert!(lim.check_at("k", 2, Duration::from_secs(60), now));
        assert!(lim.check_at("k", 2, Duration::from_secs(60), now));
        assert!(!lim.check_at("k", 2, Duration::from_secs(60), now));
    }

    #[test]
    fn la_ventana_desliza_y_libera_cupos() {
        let lim = Limiter::default();
        let now = Instant::now();
        assert!(lim.check_at("k", 1, Duration::from_secs(60), now));
        assert!(!lim.check_at("k", 1, Duration::from_secs(60), now));
        // 61 s después el cupo vuelve a estar libre.
        let later = now + Duration::from_secs(61);
        assert!(lim.check_at("k", 1, Duration::from_secs(60), later));
    }

    #[test]
    fn claves_independientes_no_se_afectan() {
        let lim = Limiter::default();
        let now = Instant::now();
        assert!(lim.check_at("a", 1, Duration::from_secs(60), now));
        assert!(lim.check_at("b", 1, Duration::from_secs(60), now));
    }

    #[test]
    fn la_limpieza_expulsa_claves_muertas() {
        let lim = Limiter::default();
        let now = Instant::now();
        // Provoca el umbral de limpieza con clases frescas (no expulsables).
        for i in 0..(CLEANUP_THRESHOLD + 10) {
            assert!(lim.check_at(&format!("old{i}"), 1, Duration::from_secs(60), now));
        }
        // Mucho después: una nueva petición dispara la limpieza global y las
        // claves viejas (todas con entradas de hace más de 24 h) desaparecen.
        let future = now + MAX_WINDOW + Duration::from_secs(60);
        assert!(lim.check_at("nueva", 1, Duration::from_secs(60), future));
        let map = lim.0.lock().unwrap();
        assert!(
            map.len() <= 2,
            "solo debe sobrevivir la clave nueva, quedaron {}",
            map.len()
        );
    }
}
