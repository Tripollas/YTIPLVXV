import { cookies } from 'next/headers'
import { resolveDisplayName } from './name-generator'

const ANON_COOKIE = 'funfun_anon_id'
const ANON_NAME_COOKIE = 'funfun_anon_name'

function randomId(): string {
  return 'guest_' + Math.random().toString(36).slice(2, 10) + Date.now().toString(36)
}

/**
 * Garantiza que el visitante tenga un userId estable y un nombre
 * anónimo persistente en cookies. Si el usuario no envía nombre,
 * usará el nombre anónimo guardado (o lo generará si no existe).
 *
 * Retorna el userId, el nombre a usar y si el nombre fue auto-generado.
 */
export async function ensureAnonIdentity(nameInput?: string | null): Promise<{
  userId: string
  displayName: string
  wasGenerated: boolean
}> {
  const store = await cookies()

  // userId
  let userId = store.get(ANON_COOKIE)?.value
  if (!userId) {
    userId = randomId()
    store.set(ANON_COOKIE, userId, {
      httpOnly: true,
      sameSite: 'lax',
      path: '/',
      maxAge: 60 * 60 * 24 * 365, // 1 año
    })
  }

  // nombre
  const provided = (nameInput || '').trim()
  if (provided) {
    // El usuario envió un nombre: lo guardamos como su nombre estable
    store.set(ANON_NAME_COOKIE, provided.slice(0, 40), {
      httpOnly: false,
      sameSite: 'lax',
      path: '/',
      maxAge: 60 * 60 * 24 * 365,
    })
    return { userId, displayName: provided.slice(0, 40), wasGenerated: false }
  }

  // No envió nombre: usar el guardado o generar uno nuevo
  let name = store.get(ANON_NAME_COOKIE)?.value
  if (!name) {
    name = resolveDisplayName(null)
    store.set(ANON_NAME_COOKIE, name, {
      httpOnly: false,
      sameSite: 'lax',
      path: '/',
      maxAge: 60 * 60 * 24 * 365,
    })
  }
  return { userId, displayName: name, wasGenerated: true }
}
