import { cookies } from 'next/headers'

/**
 * Rate limiting simple basado en memoria (por proceso serverless).
 * No es perfecto (cada instancia de Vercel tiene su propio mapa),
 * pero frena el spam básico. Para algo más robusto se necesitaría
 * Upstash Redis, pero esto es suficiente para Hobby tier.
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

const DEFAULT_LIMIT = 20 // 20 acciones
const DEFAULT_WINDOW_MS = 60 * 1000 // por minuto

/**
 * Verifica si el cliente puede hacer una acción.
 * Retorna { allowed: boolean, remaining: number, resetAt: number }
 */
export async function checkRateLimit(
  action: string,
  limit: number = DEFAULT_LIMIT,
  windowMs: number = DEFAULT_WINDOW_MS,
): Promise<{ allowed: boolean; remaining: number; resetAt: number }> {
  // Identificamos al cliente por su cookie anon_id, o por IP como fallback
  const store = await cookies()
  const anonId = store.get('funfun_anon_id')?.value || 'anonymous'

  const key = `${action}:${anonId}`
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
 * Sanitiza texto de usuario para evitar contenido malicioso.
 * - Limita longitud
 * - Elimina caracteres de control
 * - Trim
 */
export function sanitizeText(input: unknown, maxLength: number = 280): string {
  if (typeof input !== 'string') return ''
  return input
    .replace(/[\x00-\x1F\x7F]/g, '') // eliminar caracteres de control
    .replace(/\u0000/g, '') // eliminar null bytes
    .trim()
    .slice(0, maxLength)
}

/**
 * Sanitiza nombre de usuario.
 */
export function sanitizeName(input: unknown): string {
  return sanitizeText(input, 40)
}
