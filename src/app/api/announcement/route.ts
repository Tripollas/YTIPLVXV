import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { isAdmin } from '@/lib/auth'
import { sanitizeText } from '@/lib/security'
import { validateContent } from '@/lib/banned-words'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * GET /api/announcement
 * Devuelve el anuncio activo (el más reciente con active=true).
 * Público: cualquier visitante puede verlo.
 */
export async function GET() {
  try {
    const announcement = await db.announcement.findFirst({
      where: { active: true },
      orderBy: { createdAt: 'desc' },
    })
    return NextResponse.json({ announcement: announcement || null })
  } catch (err: any) {
    console.error('GET /api/announcement error:', err)
    return NextResponse.json(
      { announcement: null, error: 'No se pudo cargar el anuncio' },
      { status: 500 },
    )
  }
}

/**
 * POST /api/announcement
 * Solo admin.
 * Crea un nuevo anuncio (y desactiva los anteriores).
 * Body: { content: string }
 */
export async function POST(req: NextRequest) {
  try {
    const admin = await isAdmin()
    if (!admin) {
      return NextResponse.json({ error: 'No autorizado' }, { status: 403 })
    }

    const body = await req.json().catch(() => ({}))

    // Validar contenido + palabras bloqueadas (mismo filtro para el admin)
    const validation = validateContent(body?.content, 500, 'anuncio')
    if (!validation.ok) {
      return NextResponse.json({ error: validation.error }, { status: 400 })
    }
    const content = validation.content

    // Desactivar anuncios anteriores
    await db.announcement.updateMany({
      where: { active: true },
      data: { active: false },
    })

    // Crear nuevo anuncio
    const announcement = await db.announcement.create({
      data: { content, active: true },
    })

    return NextResponse.json({ announcement }, { status: 201 })
  } catch (err: any) {
    console.error('POST /api/announcement error:', err)
    return NextResponse.json(
      {
        error: 'No se pudo crear el anuncio',
        debug: err?.message || String(err),
      },
      { status: 500 },
    )
  }
}

/**
 * DELETE /api/announcement
 * Solo admin.
 * Desactiva el anuncio actual.
 */
export async function DELETE() {
  try {
    const admin = await isAdmin()
    if (!admin) {
      return NextResponse.json({ error: 'No autorizado' }, { status: 403 })
    }

    await db.announcement.updateMany({
      where: { active: true },
      data: { active: false },
    })

    return NextResponse.json({ ok: true })
  } catch (err: any) {
    console.error('DELETE /api/announcement error:', err)
    return NextResponse.json({ error: 'No se pudo eliminar el anuncio' }, { status: 500 })
  }
}
