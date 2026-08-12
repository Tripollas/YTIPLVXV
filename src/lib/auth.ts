import { SignJWT, jwtVerify } from 'jose'
import { cookies } from 'next/headers'

const COOKIE_NAME = 'funfun_admin_session'
const SESSION_DURATION_SECONDS = 60 * 60 * 12 // 12 horas

function getSecret(): Uint8Array {
  const secret = process.env.ADMIN_JWT_SECRET || 'funfun-dev-secret-change-me-in-prod'
  return new TextEncoder().encode(secret)
}

/**
 * Devuelve true si la contraseña provista coincide con el hash guardado
 * en ADMIN_PASSWORD_HASH (bcrypt). Si la variable no está definida, usa
 * una contraseña por defecto en texto plano (solo dev).
 */
export async function verifyAdminPassword(password: string): Promise<boolean> {
  const plaintext = process.env.ADMIN_PASSWORD
  const hash = process.env.ADMIN_PASSWORD_HASH

  if (hash) {
    // Producción: bcrypt
    const bcrypt = await import('bcryptjs')
    return bcrypt.compareSync(password, hash)
  }

  if (plaintext) {
    return password === plaintext
  }

  // Fallback de desarrollo
  return password === 'funfun-admin-2026'
}

export async function createAdminSession(): Promise<void> {
  const token = await new SignJWT({ role: 'admin' })
    .setProtectedHeader({ alg: 'HS256' })
    .setIssuedAt()
    .setExpirationTime(`${SESSION_DURATION_SECONDS}s`)
    .sign(getSecret())

  const store = await cookies()
  store.set(COOKIE_NAME, token, {
    httpOnly: true,
    secure: process.env.NODE_ENV === 'production',
    sameSite: 'lax',
    path: '/',
    maxAge: SESSION_DURATION_SECONDS,
  })
}

export async function clearAdminSession(): Promise<void> {
  const store = await cookies()
  store.delete(COOKIE_NAME)
}

export async function isAdmin(): Promise<boolean> {
  try {
    const store = await cookies()
    const token = store.get(COOKIE_NAME)?.value
    if (!token) return false
    const { payload } = await jwtVerify(token, getSecret())
    return payload?.role === 'admin'
  } catch {
    return false
  }
}
