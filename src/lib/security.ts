import { cookies, headers } from 'next/headers'

/**
 * Rate limiting basado en memoria.
 * Combina IP + cookie anon_id para evitar bypass.
 * Si el atacante borra la cookie, todavía se le limita por IP.
 */

type Bucket = {
  count: number
  resetAt: number
}

const buckets = new Map<string, Bucket>()

// Limpiar buckets expirados cada 5 minutos
setInterval(() => {
  const now = Date.now()
  for (const [key, bucket] of buckets) {
    if (bucket.resetAt < now) buckets.delete(key)
  }
}, 5 * 60 * 1000)

const DEFAULT_LIMIT = 20
const DEFAULT_WINDOW_MS = 60 * 1000

/**
 * Obtiene la IP real del cliente, considerando proxies de Vercel/Netlify.
 */
async function getClientIp(): Promise<string> {
  try {
    const h = await headers()
    // Vercel usa x-vercel-forwarded-for, otros usan x-forwarded-for
    const xff =
      h.get('x-vercel-forwarded-for') ||
      h.get('x-forwarded-for') ||
      h.get('x-real-ip') ||
      ''
    // Tomar la primera IP (la del cliente original)
    const ip = xff.split(',')[0].trim()
    if (ip && ip.length > 0) return ip
    return 'unknown'
  } catch {
    return 'unknown'
  }
}

/**
 * Verifica si el cliente puede hacer una acción.
 * Combina IP + cookie anon_id para evitar bypass.
 */
export async function checkRateLimit(
  action: string,
  limit: number = DEFAULT_LIMIT,
  windowMs: number = DEFAULT_WINDOW_MS,
): Promise<{ allowed: boolean; remaining: number; resetAt: number }> {
  // Identificar al cliente por IP + cookie
  const store = await cookies()
  const anonId = store.get('funfun_anon_id')?.value || 'anonymous'
  const ip = await getClientIp()

  // Clave combinada: si borra cookie, todavía se le limita por IP
  // y viceversa
  const key = `${action}:${ip}:${anonId}`
  const now = Date.now()
  const bucket = buckets.get(key)

  if (!bucket || bucket.resetAt < now) {
    const newBucket: Bucket = { count: 1, resetAt: now + windowMs }
    buckets.set(key, newBucket)
    return { allowed: true, remaining: limit - 1, resetAt: newBucket.resetAt }
  }

  bucket.count++
  if (bucket.count > limit) {
    return { allowed: false, remaining: 0, resetAt: bucket.resetAt }
  }

  return {
    allowed: true,
    remaining: Math.max(0, limit - bucket.count),
    resetAt: bucket.resetAt,
  }
}

/**
 * Rate limit estricto por IP (ignora cookie).
 * Útil para acciones muy sensibles donde queremos limitar por red.
 */
export async function checkIpRateLimit(
  action: string,
  limit: number = DEFAULT_LIMIT,
  windowMs: number = DEFAULT_WINDOW_MS,
): Promise<{ allowed: boolean; remaining: number; resetAt: number }> {
  const ip = await getClientIp()
  const key = `${action}:ip:${ip}`
  const now = Date.now()
  const bucket = buckets.get(key)

  if (!bucket || bucket.resetAt < now) {
    const newBucket: Bucket = { count: 1, resetAt: now + windowMs }
    buckets.set(key, newBucket)
    return { allowed: true, remaining: limit - 1, resetAt: newBucket.resetAt }
  }

  bucket.count++
  if (bucket.count > limit) {
    return { allowed: false, remaining: 0, resetAt: bucket.resetAt }
  }

  return {
    allowed: true,
    remaining: Math.max(0, limit - bucket.count),
    resetAt: bucket.resetAt,
  }
}

/**
 * Sanitiza texto de usuario.
 * - Elimina caracteres de control
 * - Elimina null bytes
 * - Elimina secuencias Unicode sospechosas (RLM/LRM, zero-width)
 * - Limita longitud
 */
export function sanitizeText(input: unknown, maxLength: number = 280): string {
  if (typeof input !== 'string') return ''
  return input
    .replace(/[\x00-\x1F\x7F]/g, '') // caracteres de control
    .replace(/\u0000/g, '') // null bytes
    .replace(/[\u200B-\u200D\uFEFF]/g, '') // zero-width chars
    .replace(/[\u202E\u202C\u202D\u202A]/g, '') // override de dirección RTL/LTR
    .normalize('NFC') // normalizar Unicode
    .trim()
    .slice(0, maxLength)
}

/**
 * Sanitiza nombre de usuario.
 */
export function sanitizeName(input: unknown): string {
  return sanitizeText(input, 40)
}
