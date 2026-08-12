import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { ensureAnonIdentity } from '@/lib/identity'
import { isAdmin } from '@/lib/auth'
import { sanitizeName, checkRateLimit } from '@/lib/security'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * POST /api/posts/[id]/vote
 * Body: { type: "like" | "dislike", name?: string }
 */
export async function POST(
  req: NextRequest,
  { params }: { params: Promise<{ id: string }> },
) {
  try {
    // Rate limit: 60 votos por minuto (1 por segundo)
    const rl = await checkRateLimit('vote', 60, 60_000)
    if (!rl.allowed) {
      return NextResponse.json(
        { error: 'Demasiados votos. Espera un minuto.' },
        { status: 429 },
      )
    }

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
    const { userId } = await ensureAnonIdentity(sanitizeName(body?.name))
    const voterId = admin ? 'admin' : userId

    const existing = await db.vote.findUnique({
      where: { postId_userId: { postId: id, userId: voterId } },
    })

    let newVote: 'like' | 'dislike' | null = type

    if (existing && existing.type === type) {
      await db.vote.delete({ where: { id: existing.id } })
      newVote = null
    } else if (existing && existing.type !== type) {
      await db.vote.update({ where: { id: existing.id }, data: { type } })
    } else {
      await db.vote.create({ data: { postId: id, userId: voterId, type } })
    }

    const [likes, dislikes] = await Promise.all([
      db.vote.count({ where: { postId: id, type: 'like' } }),
      db.vote.count({ where: { postId: id, type: 'dislike' } }),
    ])

    await db.post.update({ where: { id }, data: { likes, dislikes } })

    return NextResponse.json({ vote: newVote, likes, dislikes })
  } catch (err: any) {
    console.error('POST /api/posts/[id]/vote error:', err)
    return NextResponse.json({ error: 'No se pudo registrar el voto' }, { status: 500 })
  }
}
