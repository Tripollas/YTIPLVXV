import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { ensureAnonIdentity } from '@/lib/identity'
import { sanitizeText, checkRateLimit } from '@/lib/security'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * POST /api/posts/[id]/report
 * Cualquier usuario puede reportar un post.
 * Body: { reason: string, details?: string }
 */
export async function POST(
  req: NextRequest,
  { params }: { params: Promise<{ id: string }> },
) {
  try {
    const rl = await checkRateLimit('report_post', 5, 60_000)
    if (!rl.allowed) {
      return NextResponse.json({ error: 'Demasiados reportes. Espera.' }, { status: 429 })
    }

    const { id } = await params
    const body = await req.json().catch(() => ({}))

    const validReasons = ['bullying', 'sexual', 'hate', 'threat', 'rumor', 'spam', 'other']
    const reason = validReasons.includes(body?.reason) ? body.reason : 'other'
    const details = sanitizeText(body?.details, 200)

    const post = await db.post.findUnique({ where: { id } })
    if (!post) {
      return NextResponse.json({ error: 'Publicación no encontrada' }, { status: 404 })
    }

    const { userId } = await ensureAnonIdentity(null)

    // Verificar si ya reportó
    const existing = await db.report.findFirst({
      where: { postId: id, reporterId: userId },
    })
    if (existing) {
      return NextResponse.json({ error: 'Ya reportaste este post' }, { status: 400 })
    }

    await db.report.create({
      data: {
        postId: id,
        reporterId: userId,
        reason,
        details,
      },
    })

    // Incrementar contador en el post
    await db.post.update({
      where: { id },
      data: { reportCount: { increment: 1 } },
    })

    // Si llega a 3 reportes, marcar como pending automáticamente
    if (post.reportCount + 1 >= 3) {
      await db.post.update({
        where: { id },
        data: { status: 'pending' },
      })
    }

    return NextResponse.json({ ok: true }, { status: 201 })
  } catch (err: any) {
    console.error('POST /api/posts/[id]/report error:', err)
    return NextResponse.json({ error: 'No se pudo reportar' }, { status: 500 })
  }
}
