import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { ensureAnonIdentity } from '@/lib/identity'
import { isAdmin } from '@/lib/auth'
import { sanitizeText, sanitizeName, checkRateLimit } from '@/lib/security'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * GET /api/posts/[id]/comments
 */
export async function GET(
  _req: NextRequest,
  { params }: { params: Promise<{ id: string }> },
) {
  try {
    const { id } = await params
    const comments = await db.comment.findMany({
      where: { postId: id },
      orderBy: [{ isAdmin: 'desc' }, { createdAt: 'asc' }],
    })
    return NextResponse.json({ comments })
  } catch (err: any) {
    console.error('GET /api/posts/[id]/comments error:', err)
    return NextResponse.json({ error: 'No se pudieron cargar los comentarios' }, { status: 500 })
  }
}

/**
 * POST /api/posts/[id]/comments
 * Body: { content: string, name?: string }
 */
export async function POST(
  req: NextRequest,
  { params }: { params: Promise<{ id: string }> },
) {
  try {
    // Rate limit: 20 comentarios por minuto
    const rl = await checkRateLimit('create_comment', 20, 60_000)
    if (!rl.allowed) {
      return NextResponse.json(
        { error: 'Demasiados comentarios. Espera un minuto.' },
        { status: 429 },
      )
    }

    const { id } = await params
    const body = await req.json().catch(() => ({}))
    const content = sanitizeText(body?.content, 280)
    if (!content) {
      return NextResponse.json({ error: 'El comentario no puede estar vacío' }, { status: 400 })
    }

    const post = await db.post.findUnique({ where: { id } })
    if (!post) {
      return NextResponse.json({ error: 'Publicación no encontrada' }, { status: 404 })
    }

    const admin = await isAdmin()
    const { userId, displayName } = await ensureAnonIdentity(sanitizeName(body?.name))

    const comment = await db.comment.create({
      data: {
        postId: id,
        author: admin ? 'Admin' : displayName,
        authorId: admin ? 'admin' : userId,
        isAdmin: admin,
        content,
      },
    })

    return NextResponse.json({ comment }, { status: 201 })
  } catch (err: any) {
    console.error('POST /api/posts/[id]/comments error:', err)
    return NextResponse.json(
      {
        error: 'No se pudo crear el comentario',
        debug: err?.message || String(err),
        code: err?.code || 'UNKNOWN',
      },
      { status: 500 },
    )
  }
}
