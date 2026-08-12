import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { ensureAnonIdentity } from '@/lib/identity'
import { isAdmin } from '@/lib/auth'

export const dynamic = 'force-dynamic'

/**
 * POST /api/posts/[id]/vote
 * Body: { type: "like" | "dislike", name?: string }
 * - Toggle: si ya existe el voto del mismo tipo, lo quita.
 * - Cambio: si existe voto del otro tipo, lo reemplaza.
 */
export async function POST(
  req: NextRequest,
  { params }: { params: Promise<{ id: string }> },
) {
  try {
    const { id } = await params
    const body = await req.json().catch(() => ({}))
    const type = body?.type === 'like' ? 'like' : body?.type === 'dislike' ? 'dislike' : null

    if (!type) {
      return NextResponse.json({ error: 'Tipo de voto inválido' }, { status: 400 })
    }

    const post = await db.post.findUnique({ where: { id } })
    if (!post) {
      return NextResponse.json({ error: 'Publicación no encontrada' }, { status: 404 })
    }

    const admin = await isAdmin()
    const { userId } = await ensureAnonIdentity(body?.name)
    const voterId = admin ? 'admin' : userId

    const existing = await db.vote.findUnique({
      where: { postId_userId: { postId: id, userId: voterId } },
    })

    let newVote: 'like' | 'dislike' | null = type

    if (existing && existing.type === type) {
      // Quitar voto
      await db.vote.delete({ where: { id: existing.id } })
      newVote = null
    } else if (existing && existing.type !== type) {
      // Reemplazar voto existente
      await db.vote.update({
        where: { id: existing.id },
        data: { type },
      })
    } else {
      // Crear nuevo voto
      await db.vote.create({
        data: { postId: id, userId: voterId, type },
      })
    }

    // Recalcular contadores desde la base de datos para evitar desincronía
    const [likes, dislikes] = await Promise.all([
      db.vote.count({ where: { postId: id, type: 'like' } }),
      db.vote.count({ where: { postId: id, type: 'dislike' } }),
    ])

    await db.post.update({
      where: { id },
      data: { likes, dislikes },
    })

    return NextResponse.json({
      vote: newVote,
      likes,
      dislikes,
    })
  } catch (err) {
    console.error('POST /api/posts/[id]/vote error:', err)
    return NextResponse.json({ error: 'No se pudo registrar el voto' }, { status: 500 })
  }
}
