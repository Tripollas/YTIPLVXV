import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { ensureAnonIdentity } from '@/lib/identity'
import { isAdmin } from '@/lib/auth'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * GET /api/posts
 * Devuelve todas las publicaciones, ordenadas con admin primero y luego por fecha.
 */
export async function GET() {
  try {
    const posts = await db.post.findMany({
      orderBy: [{ isAdmin: 'desc' }, { createdAt: 'desc' }],
      include: {
        comments: {
          orderBy: [{ isAdmin: 'desc' }, { createdAt: 'asc' }],
        },
      },
    })

    return NextResponse.json({ posts })
  } catch (err: any) {
    console.error('GET /api/posts error:', err)
    return NextResponse.json(
      {
        error: 'No se pudieron cargar las publicaciones',
        debug: err?.message || String(err),
        code: err?.code || 'UNKNOWN',
      },
      { status: 500 },
    )
  }
}

/**
 * POST /api/posts
 * Crea una nueva publicación.
 * Body: { content: string, name?: string }
 */
export async function POST(req: NextRequest) {
  try {
    const body = await req.json().catch(() => ({}))
    const content = (body?.content || '').toString().trim()
    if (!content) {
      return NextResponse.json({ error: 'El contenido no puede estar vacío' }, { status: 400 })
    }
    if (content.length > 280) {
      return NextResponse.json({ error: 'Máximo 280 caracteres' }, { status: 400 })
    }

    const admin = await isAdmin()
    const { userId, displayName } = await ensureAnonIdentity(body?.name)

    const post = await db.post.create({
      data: {
        author: admin ? 'Admin' : displayName,
        authorId: admin ? 'admin' : userId,
        isAdmin: admin,
        content,
      },
      include: { comments: true },
    })

    return NextResponse.json({ post }, { status: 201 })
  } catch (err: any) {
    console.error('POST /api/posts error:', err)
    return NextResponse.json(
      {
        error: 'No se pudo crear la publicación',
        debug: err?.message || String(err),
        code: err?.code || 'UNKNOWN',
      },
      { status: 500 },
    )
  }
}
