//! Limitador de peticiones por ventana deslizante en memoria.
//!
//! Protege contra spam y saturación sin almacenar nada en la base de datos ni
//! exponer IPs. En un despliegue multi-instancia convendría migrar a Redis
//! (documentado como limitación en docs/SECURITY.md).

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Limiter(Mutex<HashMap<String, VecDeque<Instant>>>);

impl Limiter {
    /// Devuelve `true` si la operación está permitida dentro de `window`
    /// (máximo `max` eventos por ventana y clave).
    pub fn check(&self, key: &str, max: u32, window: Duration) -> bool {
        let mut map = self.0.lock().unwrap();
        let now = Instant::now();

        let queue = map.entry(key.to_string()).or_default();
        while let Some(front) = queue.front() {
            if now.duration_since(*front) > window {
                queue.pop_front();
            } else {
                break;
            }
        }

        if queue.len() >= max as usize {
            return false;
        }
        queue.push_back(now);

        // Limpieza ligera de claves muertas para no crecer indefinidamente.
        if map.len() > 8192 {
            map.retain(|_, q| !q.is_empty());
        }
        true
    }
}
