import { NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { isAdmin } from '@/lib/auth'
import { checkRateLimit } from '@/lib/security'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * POST /api/posts/delete-all
 * Solo admin.
 *
 * Borra TODAS las publicaciones EXCEPTO:
 *  - Las del admin (isAdmin = true)
 *  - La publicación con más likes (la más popular)
 *
 * Body: { confirm: "yes" } para confirmar.
 */
export async function POST(req: Request) {
  try {
    const admin = await isAdmin()
    if (!admin) {
      return NextResponse.json({ error: 'No autorizado' }, { status: 403 })
    }

    // Rate limit estricto: 1 borrado masivo por minuto
    const rl = await checkRateLimit('delete_all_posts', 1, 60_000)
    if (!rl.allowed) {
      return NextResponse.json(
        { error: 'Demasiados borrados. Espera un minuto.' },
        { status: 429 },
      )
    }

    const body = await req.json().catch(() => ({}))
    if (body?.confirm !== 'yes') {
      return NextResponse.json(
        { error: 'Confirmación requerida', message: 'Envía { "confirm": "yes" } para confirmar.' },
        { status: 400 },
      )
    }

    // 1. Encontrar la publicación con más likes (que NO sea del admin,
    //    porque las del admin ya se van a conservar)
    const topLiked = await db.post.findFirst({
      where: { isAdmin: false },
      orderBy: [{ likes: 'desc' }, { createdAt: 'asc' }],
      select: { id: true, author: true, likes: true, content: true },
    })

    // 2. Construir la condición de los posts a borrar:
    //    - No son del admin
    //    - No son el topLiked (si existe)
    const whereClause: any = {
      isAdmin: false,
      ...(topLiked ? { id: { not: topLiked.id } } : {}),
    }

    // 3. Contar cuántos se van a borrar
    const toDeleteCount = await db.post.count({ where: whereClause })

    // 4. Borrar (los comentarios y votos se borran en cascada)
    const deleted = await db.post.deleteMany({ where: whereClause })

    return NextResponse.json({
      ok: true,
      deletedCount: deleted.count,
      preserved: {
        topLiked: topLiked
          ? {
              id: topLiked.id,
              author: topLiked.author,
              likes: topLiked.likes,
              contentPreview: topLiked.content.slice(0, 60) + (topLiked.content.length > 60 ? '...' : ''),
            }
          : null,
        adminPosts: 'preservados (no se cuentan aquí)',
      },
      message: `Se borraron ${deleted.count} publicaciones. Se conservaron las del admin y la más liked.`,
    })
  } catch (err: any) {
    console.error('POST /api/posts/delete-all error:', err)
    return NextResponse.json(
      {
        error: 'No se pudo completar el borrado',
        debug: err?.message || String(err),
        code: err?.code || 'UNKNOWN',
      },
      { status: 500 },
    )
  }
}
