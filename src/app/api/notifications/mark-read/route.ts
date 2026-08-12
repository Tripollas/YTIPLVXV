import { NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { cookies } from 'next/headers'
import { isAdmin } from '@/lib/auth'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * POST /api/notifications/mark-read
 * Marca todas las notificaciones del usuario como leídas.
 */
export async function POST() {
  try {
    const store = await cookies()
    const userId = store.get('funfun_anon_id')?.value

    if (!userId) {
      return NextResponse.json({ ok: true, marked: 0 })
    }

    const admin = await isAdmin()
    const where = admin ? { userId: { in: [userId, 'admin'] } } : { userId }

    const result = await db.notification.updateMany({
      where: { ...where, read: false },
      data: { read: true },
    })

    return NextResponse.json({ ok: true, marked: result.count })
  } catch (err: any) {
    console.error('POST /api/notifications/mark-read error:', err)
    return NextResponse.json({ error: 'No se pudo marcar como leídas' }, { status: 500 })
  }
}
