//! Validación estricta de entradas. Nada de lo que llega del cliente se
//! considera fiable: todo texto se limpia y se limita aquí (y las consultas
//! SQL son siempre parametrizadas, nunca concatenadas).

use crate::error::{FunError, FunResult};
use uuid::Uuid;

/// Limpia texto de usuario: recorta, rechaza vacío y caracteres de control.
pub fn clean_text(raw: &str, max_chars: usize) -> FunResult<String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(FunError::BadRequest("el contenido está vacío".to_string()));
    }
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(FunError::BadRequest(
            "el contenido tiene caracteres no válidos".to_string(),
        ));
    }
    if text.chars().count() > max_chars {
        return Err(FunError::BadRequest(format!(
            "el contenido supera el límite de {max_chars} caracteres"
        )));
    }
    Ok(text.to_string())
}

/// Valida un nombre personalizado: 3-24 caracteres, letras/números/espacios/
/// guiones; colapsa espacios; rechaza ofensivos y reservados.
pub fn validate_display_name(raw: &str) -> FunResult<String> {
    let mut name = String::new();
    let mut prev_space = true; // también recorta espacios iniciales
    for c in raw.trim().chars() {
        let is_space = c == ' ';
        if is_space && prev_space {
            continue;
        }
        prev_space = is_space;
        name.push(if is_space { ' ' } else { c });
    }
    let name = name.trim_end().to_string();

    let len = name.chars().count();
    if !(3..=24).contains(&len) {
        return Err(FunError::BadRequest(
            "el nombre debe tener entre 3 y 24 caracteres".to_string(),
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_')
    {
        return Err(FunError::BadRequest(
            "el nombre solo admite letras, números, espacios y guiones".to_string(),
        ));
    }
    if name.chars().all(|c| c.is_numeric()) {
        return Err(FunError::BadRequest(
            "el nombre no puede ser solo números".to_string(),
        ));
    }
    if !crate::names::is_clean_custom_name(&name) {
        return Err(FunError::BadRequest(
            "ese nombre no está permitido".to_string(),
        ));
    }
    Ok(name)
}

pub fn parse_uuid(raw: &str) -> FunResult<Uuid> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| FunError::BadRequest("identificador no válido".to_string()))
}

/// Cursor opaco de paginación: "<microsegundos_unix>:<uuid>".
pub fn make_cursor(created_micro: i64, id: Uuid) -> String {
    format!("{created_micro}:{}", id.as_simple())
}

pub fn parse_cursor(raw: &str) -> FunResult<(time::OffsetDateTime, Uuid)> {
    let (ts, id) = raw
        .trim()
        .split_once(':')
        .ok_or_else(|| FunError::BadRequest("cursor no válido".to_string()))?;
    let micro: i64 = ts
        .parse()
        .map_err(|_| FunError::BadRequest("cursor no válido".to_string()))?;
    let id = parse_uuid(id)?;
    let timestamp = time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(micro) * 1000)
        .map_err(|_| FunError::BadRequest("cursor no válido".to_string()))?;
    Ok((timestamp, id))
}
