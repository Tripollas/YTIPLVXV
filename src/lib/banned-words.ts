import { sanitizeText } from './security'

/**
 * Lista de palabras bloqueadas en Fun Fun endb.
 * Se comparan en minúsculas y sin acentos.
 */
export const BLOCKED_WORDS: string[] = [
  'adiz',
  'claudia',
  'samantha',
]

/**
 * Patrones de ataque/spam conocidos.
 * Si el contenido coincide con alguno, se bloquea.
 * Estos patrones detectan: XSS, SQLi, spam de "hack", PoC, etc.
 */
const ATTACK_PATTERNS: RegExp[] = [
  /\[SECTEST/i,
  /\[BORRAR\]/i,
  /vulnerabilizada/i,
  /vulnerada.*seguridad/i,
  /pag.*sido.*hack/i,
  /hackeada/i,
  /pwned/i,
  /ip\s*publica/i,
  /regalito\s*informatico/i,
  /PoC\s*de/i,
  /\bPoC\b.*vuln/i,
  /estudiante.*grado.*gracias/i,
  /dropped\s*your\s*database/i,
  /<script/i,
  /javascript:/i,
  /onerror\s*=/i,
  /onload\s*=/i,
  /<iframe/i,
  /<img[^>]*onerror/i,
  /document\.cookie/i,
  /window\.location\s*=/i,
  /eval\s*\(/i,
  /fetch\s*\(\s*['"]https?:/i,
  /SELECT\s+.*\s+FROM\s+/i,
  /DROP\s+TABLE/i,
  /UNION\s+SELECT/i,
  /;\s*DROP\s/i,
  /OR\s+1\s*=\s*1/i,
  /'OR'1'='1/i,
]

/**
 * Normaliza un texto para comparación.
 */
function normalize(text: string): string {
  return text
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/ñ/g, 'n')
    .replace(/ü/g, 'u')
}

/**
 * Verifica si un texto contiene alguna palabra bloqueada.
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
 * Verifica si un texto coincide con patrones de ataque conocidos.
 */
export function findAttackPatterns(text: string): string[] {
  const found: string[] = []
  for (const pattern of ATTACK_PATTERNS) {
    if (pattern.test(text)) {
      found.push(pattern.source)
    }
  }
  return found
}

/**
 * Versión estricta: detecta solo la palabra completa (no subcadenas).
 */
export function findBlockedWordsStrict(text: string): string[] {
  const normalized = normalize(text)
  const found: string[] = []
  for (const word of BLOCKED_WORDS) {
    const normalizedWord = normalize(word)
    const regex = new RegExp(`\\b${normalizedWord.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\b`, 'g')
    if (regex.test(normalized)) {
      found.push(word)
    }
  }
  return found
}

/**
 * Sanitiza + valida el contenido.
 * Bloquea: palabras prohibidas, patrones de ataque XSS/SQLi, spam.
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

  // 1. Palabras bloqueadas
  const blocked = findBlockedWords(content)
  if (blocked.length > 0) {
    return { ok: false, error: `No se ha podido enviar tu mensaje` }
  }

  // 2. Patrones de ataque (XSS, SQLi, spam de "hack")
  const attacks = findAttackPatterns(content)
  if (attacks.length > 0) {
    console.warn('[SECURITY] Contenido bloqueado por patrón de ataque:', {
      patterns: attacks,
      preview: content.slice(0, 80),
    })
    return { ok: false, error: `No se ha podido enviar tu mensaje` }
  }

  return { ok: true, content }
}
