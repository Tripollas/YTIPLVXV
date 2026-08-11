import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { isAdmin } from '@/lib/auth'

export const dynamic = 'force-dynamic'

/**
 * DELETE /api/posts/[id]/comments/[commentId]
 * Solo el admin puede borrar comentarios.
 */
export async function DELETE(
  _req: NextRequest,
  { params }: { params: Promise<{ id: string; commentId: string }> },
) {
  try {
    const admin = await isAdmin()
    if (!admin) {
      return NextResponse.json({ error: 'No autorizado' }, { status: 403 })
    }

    const { id, commentId } = await params
    await db.comment.delete({ where: { id: commentId, postId: id } })

    return NextResponse.json({ ok: true })
  } catch (err) {
    console.error('DELETE /api/posts/[id]/comments/[commentId] error:', err)
    return NextResponse.json({ error: 'No se pudo eliminar el comentario' }, { status: 500 })
  }
}
