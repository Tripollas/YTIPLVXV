import { NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { cookies } from 'next/headers'
import { isAdmin } from '@/lib/auth'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * GET /api/feed-status
 * Devuelve el estado actual del feed para que el frontend pueda detectar:
 * - Nuevos posts (cuando alguien publica algo)
 * - Notificaciones no leídas (comentarios en tus posts)
 *
 * Esto permite mostrar el banner "Recarga para ver X mensajes nuevos"
 * y el badge de la campana de notificaciones.
 */
export async function GET() {
  try {
    // Total de posts y timestamp del más reciente
    const totalPosts = await db.post.count()
    const latestPost = await db.post.findFirst({
      orderBy: { createdAt: 'desc' },
      select: { createdAt: true },
    })

    // Notificaciones no leídas del usuario actual
    const store = await cookies()
    const userId = store.get('funfun_anon_id')?.value

    let unreadCount = 0
    if (userId) {
      const admin = await isAdmin()
      const where = admin ? { userId: { in: [userId, 'admin'] } } : { userId }
      unreadCount = await db.notification.count({
        where: { ...where, read: false },
      })
    }

    return NextResponse.json({
      totalPosts,
      latestPostCreatedAt: latestPost?.createdAt || null,
      unreadNotifications: unreadCount,
      timestamp: new Date().toISOString(),
    })
  } catch (err: any) {
    console.error('GET /api/feed-status error:', err)
    return NextResponse.json(
      {
        totalPosts: 0,
        latestPostCreatedAt: null,
        unreadNotifications: 0,
        error: err?.message,
      },
      { status: 500 },
    )
  }
}
