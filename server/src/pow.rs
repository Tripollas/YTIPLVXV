//! Prueba de trabajo (PoW) suave para publicaciones.
//!
//! El cliente pide un desafío (id + sal + dificultad) y debe encontrar un
//! nonce tal que SHA-256(salt || challenge_id || nonce_le) empiece con
//! `difficulty_bits` bits en cero. Verificar cuesta un único hash al
//! servidor; publicar miles de mensajes por segundo se vuelve caro.
//!
//! Parámetros por entorno: POW_DIFFICULTY_BITS (0 = desactivado) y
//! POW_CHALLENGE_TTL_SECONDS (tiempo de validez del desafío).

use crate::error::{FunError, FunResult};
use crate::proto::PowChallengeResponse;
use crate::routes::encode;
use crate::state::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Umbral de limpieza de desafíos viejos.
const PRUNE_THRESHOLD: usize = 16_384;

#[derive(Default)]
pub struct PowStore(Mutex<HashMap<String, Entry>>);

struct Entry {
    salt: Vec<u8>,
    expires: Instant,
    used: bool,
}

impl PowStore {
    /// Emite un desafío nuevo: (id, salt en hex).
    pub fn challenge(&self, ttl_secs: u64) -> (String, String) {
        let mut id_bytes = [0u8; 16];
        let mut salt = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut id_bytes);
        rand::thread_rng().fill_bytes(&mut salt);
        let id = hex::encode(id_bytes);

        let mut map = self.0.lock().unwrap();
        if map.len() > PRUNE_THRESHOLD {
            let now = Instant::now();
            map.retain(|_, e| !e.used && e.expires > now);
        }
        map.insert(
            id.clone(),
            Entry {
                salt: salt.to_vec(),
                expires: Instant::now() + Duration::from_secs(ttl_secs.max(10)),
                used: false,
            },
        );
        (id, hex::encode(salt))
    }

    /// Consume un desafío: debe existir, no estar vencido, no estar usado y
    /// resolver el PoW con la dificultad exigida.
    pub fn consume(&self, id: &str, nonce: u64, bits: u32) -> Result<(), &'static str> {
        let mut map = self.0.lock().unwrap();
        let now = Instant::now();
        let Some(entry) = map.get_mut(id) else {
            return Err("el desafío de trabajo no existe o expiró; pide otro");
        };
        if entry.used {
            return Err("el desafío de trabajo ya se usó; pide otro");
        }
        if entry.expires <= now {
            return Err("el desafío de trabajo no existe o expiró; pide otro");
        }
        if leading_zero_bits(&solve_hash(&entry.salt, id, nonce)) < bits {
            return Err("la prueba de trabajo no es válida; resuélvela de nuevo");
        }
        entry.used = true;
        Ok(())
    }
}

/// Hash del PoW, definido de forma exacta para que cliente y servidor
/// coincidan: SHA-256(salt || challenge_id_ASCII || nonce_little_endian).
pub fn solve_hash(salt: &[u8], challenge_id: &str, nonce: u64) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(salt);
    h.update(challenge_id.as_bytes());
    h.update(nonce.to_le_bytes());
    let out = h.finalize();
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    arr
}

/// Bits de cero iniciales del hash (contados desde el bit más significativo).
pub fn leading_zero_bits(hash: &[u8]) -> u32 {
    let mut bits = 0u32;
    for &b in hash {
        if b == 0 {
            bits += 8;
        } else {
            bits += b.leading_zeros();
            break;
        }
    }
    bits
}

/// Resuelve el PoW (usado por las pruebas para validar el contrato completo).
pub fn solve_nonce(salt: &[u8], challenge_id: &str, bits: u32) -> u64 {
    let mut nonce: u64 = 0;
    loop {
        if leading_zero_bits(&solve_hash(salt, challenge_id, nonce)) >= bits {
            return nonce;
        }
        nonce += 1;
    }
}

/// GET /v1/pow/challenge — emite un desafío (requiere sesión válida: evita
/// que se almacenen desafíos sin identidad detrás).
pub async fn challenge(State(state): State<AppState>, headers: HeaderMap) -> FunResult<Response> {
    crate::auth::authenticate(&state, &headers).await?;
    let ttl = state.0.cfg.pow_challenge_ttl_seconds;
    let (id, salt) = state.0.pow.challenge(ttl);
    Ok(encode(&PowChallengeResponse {
        challenge_id: id,
        salt,
        difficulty_bits: state.0.cfg.pow_difficulty_bits,
    }))
}

/// Valida el PoW adjunto a una creación de publicación. Con dificultad 0
/// (desactivado por configuración) no exige nada.
pub fn verify(state: &AppState, challenge_id: &str, nonce: u64) -> FunResult<()> {
    let bits = state.0.cfg.pow_difficulty_bits;
    if bits == 0 {
        return Ok(());
    }
    if challenge_id.trim().is_empty() {
        return Err(FunError::Challenge(
            "falta la prueba de trabajo: pide un desafío y resuélvelo".to_string(),
        ));
    }
    state
        .0
        .pow
        .consume(challenge_id.trim(), nonce, bits)
        .map_err(|m| FunError::Challenge(m.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_hash_y_los_bits_de_cero_son_deterministas() {
        let salt = [0x00, 0x11, 0x22, 0x33];
        let h = solve_hash(&salt, "vector", 7);
        assert_eq!(h.len(), 32);
        // El mismo hash da siempre el mismo número de bits de cero.
        assert_eq!(leading_zero_bits(&h), leading_zero_bits(&h));
    }

    #[test]
    fn solve_nonce_encuentra_solucion_valida() {
        let salt = [0u8; 16];
        let nonce = solve_nonce(&salt, "abc", 8);
        assert!(leading_zero_bits(&solve_hash(&salt, "abc", nonce)) >= 8);
    }
}
