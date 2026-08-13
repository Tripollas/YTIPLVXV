import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { ensureAnonIdentity } from '@/lib/identity'
import { isAdmin } from '@/lib/auth'
import { sanitizeText, sanitizeName, checkRateLimit } from '@/lib/security'
import { validateContent } from '@/lib/banned-words'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * Verifica un token de Turnstile contra Cloudflare.
 */
async function verifyTurnstile(token: string | undefined): Promise<boolean> {
  const secret = process.env.TURNSTILE_SECRET_KEY
  if (!secret) return true // modo dev
  if (!token) return false
  try {
    const formData = new URLSearchParams()
    formData.append('secret', secret)
    formData.append('response', token)
    const cfRes = await fetch('https://challenges.cloudflare.com/turnstile/v0/siteverify', {
      method: 'POST',
      body: formData,
    })
    const cfData = await cfRes.json()
    return cfData.success === true
  } catch {
    return false
  }
}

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

    // Verificar Turnstile (anti-bot)
    const turnstileOk = await verifyTurnstile(body?.turnstileToken)
    if (!turnstileOk) {
      return NextResponse.json(
        { error: 'Verificación anti-bot fallida. Recarga e intenta de nuevo.' },
        { status: 403 },
      )
    }

    // Validar contenido + palabras bloqueadas
    const validation = validateContent(body?.content, 280, 'comentario')
    if (!validation.ok) {
      return NextResponse.json({ error: validation.error }, { status: 400 })
    }
    const content = validation.content

    // Validar nombre del autor
    const authorName = sanitizeName(body?.name)
    const authorBlocked = authorName ? validateContent(authorName, 40, 'nombre') : null
    if (authorBlocked && !authorBlocked.ok) {
      return NextResponse.json({ error: authorBlocked.error }, { status: 400 })
    }

    const post = await db.post.findUnique({ where: { id } })
    if (!post) {
      return NextResponse.json({ error: 'Publicación no encontrada' }, { status: 404 })
    }

    const admin = await isAdmin()
    const { userId, displayName } = await ensureAnonIdentity(authorName)

    const comment = await db.comment.create({
      data: {
        postId: id,
        author: admin ? 'Admin' : displayName,
        authorId: admin ? 'admin' : userId,
        isAdmin: admin,
        content,
      },
    })

    // Crear notificación para el autor del post (si no es el mismo que comenta)
    if (post.authorId !== (admin ? 'admin' : userId)) {
      try {
        await db.notification.create({
          data: {
            userId: post.authorId, // destinatario = autor del post
            postId: id,
            commentId: comment.id,
            actorName: admin ? 'Admin' : displayName,
          },
        })
      } catch (notifErr) {
        // Si falla la notificación, no rompemos el comentario
        console.error('No se pudo crear notificación:', notifErr)
      }
    }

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
