import { NextRequest, NextResponse } from 'next/server'
import { verifyAdminPassword, createAdminSession } from '@/lib/auth'

export const dynamic = 'force-dynamic'

/**
 * POST /api/admin/login
 * Body: { password: string }
 */
export async function POST(req: NextRequest) {
  try {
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
