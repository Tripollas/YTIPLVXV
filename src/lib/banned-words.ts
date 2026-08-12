import { sanitizeText } from './security'

/**
 * Lista de palabras bloqueadas en Fun Fun endb.
 * Se comparan en minúsculas y sin acentos, así que:
 *   "Camacho", "camacho", "CAMACHO", "Cámáchó" → todas se detectan.
 *
 * Para agregar una palabra nueva, simplemente agrégala al array.
 */
export const BLOCKED_WORDS: string[] = [
  'camacho',
  'adiz',
  'claudia'
  'samantha',
]

/**
 * Normaliza un texto para comparación:
 * - minúsculas
 * - sin acentos
 * - sin diéresis
 * - sin eñe (ñ → n)
 */
function normalize(text: string): string {
  return text
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '') // quita acentos
    .replace(/ñ/g, 'n')
    .replace(/ü/g, 'u')
}

/**
 * Verifica si un texto contiene alguna palabra bloqueada.
 * Detecta la palabra como subcadena (así "camachito" o "camacho123" también se bloquean).
 *
 * Retorna la lista de palabras bloqueadas encontradas (vacío si todo OK).
 */
export function findBlockedWords(text: string): string[] {
  const normalized = normalize(text)
  const found: string[] = []
  for (const word of BLOCKED_WORDS) {
    const normalizedWord = normalize(word)
    if (normalized.includes(normalizedWord)) {
      found.push(word)
    }
  }
  return found
}

/**
 * Versión estricta: detecta solo la palabra completa (no subcadenas).
 * Útil si en el futuro quieres ser menos agresivo.
 */
export function findBlockedWordsStrict(text: string): string[] {
  const normalized = normalize(text)
  const found: string[] = []
  for (const word of BLOCKED_WORDS) {
    const normalizedWord = normalize(word)
    // \b = límite de palabra
    const regex = new RegExp(`\\b${normalizedWord.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\b`, 'g')
    if (regex.test(normalized)) {
      found.push(word)
    }
  }
  return found
}

/**
 * Sanitiza + valida el contenido.
 * Retorna { ok: true, content } si todo está bien.
 * Retorna { ok: false, error } si hay una palabra bloqueada u otro problema.
 */
export function validateContent(
  raw: unknown,
  maxLength: number = 280,
  label: string = 'mensaje',
): { ok: true; content: string } | { ok: false; error: string } {
  const content = sanitizeText(raw, maxLength)
  if (!content) {
    return { ok: false, error: `El ${label} no puede estar vacío` }
  }

  const blocked = findBlockedWords(content)
  if (blocked.length > 0) {
    // No revelamos qué palabra específica fue, para no dar pistas
    return {
      ok: false,
      error: `No se ha podido enviar tu mensaje`,
    }
  }

  return { ok: true, content }
}
