import { NextRequest, NextResponse } from 'next/server'
import { verifyAdminPassword, createAdminSession } from '@/lib/auth'
import { checkRateLimit } from '@/lib/security'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * POST /api/admin/login
 * Body: { password: string }
 * Rate limit estricto: 5 intentos por minuto por IP (anti fuerza bruta)
 */
export async function POST(req: NextRequest) {
  try {
    // Rate limit estricto: 5 intentos de login por minuto
    const rl = await checkRateLimit('admin_login', 5, 60_000)
    if (!rl.allowed) {
      return NextResponse.json(
        { error: 'Demasiados intentos. Espera un minuto.' },
        { status: 429 },
      )
    }

    const body = await req.json().catch(() => ({}))
    const password = (body?.password || '').toString()

    if (!password) {
      return NextResponse.json({ error: 'Contraseña requerida' }, { status: 400 })
    }

    const ok = await verifyAdminPassword(password)
    if (!ok) {
      return NextResponse.json({ error: 'Contraseña incorrecta' }, { status: 401 })
    }

    await createAdminSession()
    return NextResponse.json({ ok: true, isAdmin: true })
  } catch (err) {
    console.error('POST /api/admin/login error:', err)
    return NextResponse.json({ error: 'Error al iniciar sesión' }, { status: 500 })
  }
}
