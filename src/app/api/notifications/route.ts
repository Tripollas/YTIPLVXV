import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { cookies } from 'next/headers'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * GET /api/notifications
 * Devuelve las notificaciones del usuario actual (basado en cookie anon_id).
 * El admin ve las suyas (todas las dirigidas a 'admin').
 */
export async function GET(req: NextRequest) {
  try {
    const store = await cookies()
    const userId = store.get('funfun_anon_id')?.value

    if (!userId) {
      return NextResponse.json({ notifications: [], unreadCount: 0 })
    }

    // Si el usuario es admin, también vemos las notificaciones 'admin'
    // Para eso verificamos el JWT (sin exponer la lógica aquí, importamos)
    const { isAdmin } = await import('@/lib/auth')
    const admin = await isAdmin()

    const where = admin ? { userId: { in: [userId, 'admin'] } } : { userId }

    const notifications = await db.notification.findMany({
      where,
      orderBy: { createdAt: 'desc' },
      take: 30, // últimas 30
    })

    const unreadCount = await db.notification.count({
      where: { ...where, read: false },
    })

    return NextResponse.json({ notifications, unreadCount })
  } catch (err: any) {
    console.error('GET /api/notifications error:', err)
    return NextResponse.json(
      { notifications: [], unreadCount: 0, error: err?.message },
      { status: 500 },
    )
  }
}
