import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { isAdmin } from '@/lib/auth'
import { checkRateLimit } from '@/lib/security'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * POST /api/posts/[id]/moderate
 * Solo admin. Aprueba o rechaza un post pending.
 * Body: { action: "approve" | "reject" }
 */
export async function POST(
  req: NextRequest,
  { params }: { params: Promise<{ id: string }> },
) {
  try {
    const admin = await isAdmin()
    if (!admin) {
      return NextResponse.json({ error: 'No autorizado' }, { status: 403 })
    }

    const rl = await checkRateLimit('moderate_post', 30, 60_000)
    if (!rl.allowed) {
      return NextResponse.json({ error: 'Demasiado rápido' }, { status: 429 })
    }

    const { id } = await params
    const body = await req.json().catch(() => ({}))
    const action = body?.action === 'approve' ? 'approve' : body?.action === 'reject' ? 'reject' : null

    if (!action) {
      return NextResponse.json({ error: 'Acción inválida' }, { status: 400 })
    }

    const newStatus = action === 'approve' ? 'approved' : 'rejected'

    await db.post.update({
      where: { id },
      data: { status: newStatus },
    })

    return NextResponse.json({ ok: true, status: newStatus })
  } catch (err: any) {
    console.error('POST /api/posts/[id]/moderate error:', err)
    return NextResponse.json({ error: 'No se pudo moderar' }, { status: 500 })
  }
}
