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
 * Si no hay secret configurado, acepta (modo dev).
 */
async function verifyTurnstile(token: string | undefined): Promise<boolean> {
  const secret = process.env.TURNSTILE_SECRET_KEY
  if (!secret) return true // modo dev: aceptar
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

type SortOption = 'newest' | 'oldest' | 'most_liked' | 'least_liked' | 'most_commented'
type FilterOption = 'all' | 'admin' | 'users'

const VALID_SORTS: SortOption[] = ['newest', 'oldest', 'most_liked', 'least_liked', 'most_commented']
const VALID_FILTERS: FilterOption[] = ['all', 'admin', 'users']

function parseSort(input: string | null): SortOption {
  const v = (input || 'newest') as SortOption
  return VALID_SORTS.includes(v) ? v : 'newest'
}

function parseFilter(input: string | null): FilterOption {
  const v = (input || 'all') as FilterOption
  return VALID_FILTERS.includes(v) ? v : 'all'
}

function buildOrderBy(sort: SortOption) {
  // El admin SIEMPRE va primero, luego aplicamos el sort elegido
  const orderBy: any[] = [{ isAdmin: 'desc' }]
  switch (sort) {
    case 'newest':
      orderBy.push({ createdAt: 'desc' })
      break
    case 'oldest':
      orderBy.push({ createdAt: 'asc' })
      break
    case 'most_liked':
      orderBy.push({ likes: 'desc' })
      break
    case 'least_liked':
      orderBy.push({ likes: 'asc' })
      break
    case 'most_commented':
      orderBy.push({ comments: { _count: 'desc' } })
      break
  }
  return orderBy
}

function buildWhere(filter: FilterOption) {
  if (filter === 'admin') return { isAdmin: true }
  if (filter === 'users') return { isAdmin: false }
  return {}
}

/**
 * GET /api/posts?sort=newest|oldest|most_liked|least_liked|most_commented&filter=all|admin|users&search=texto
 */
export async function GET(req: NextRequest) {
  try {
    const url = new URL(req.url)
    const sort = parseSort(url.searchParams.get('sort'))
    const filter = parseFilter(url.searchParams.get('filter'))
    const search = sanitizeText(url.searchParams.get('search'), 100)

    const where: any = buildWhere(filter)
    if (search) {
      where.content = { contains: search, mode: 'insensitive' }
    }

    const posts = await db.post.findMany({
      where,
      orderBy: buildOrderBy(sort),
      include: {
        comments: {
          orderBy: [{ isAdmin: 'desc' }, { createdAt: 'asc' }],
        },
        _count: { select: { comments: true } },
      },
    })

    return NextResponse.json({ posts, count: posts.length })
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
    // Rate limit estricto: 5 publicaciones por minuto por IP+cookie
    const rl = await checkRateLimit('create_post', 5, 60_000)
    if (!rl.allowed) {
      return NextResponse.json(
        { error: 'Demasiadas publicaciones. Espera un minuto.' },
        { status: 429 },
      )
    }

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
    const validation = validateContent(body?.content, 280, 'contenido')
    if (!validation.ok) {
      return NextResponse.json({ error: validation.error }, { status: 400 })
    }
    const content = validation.content

    // También validamos el nombre del autor
    const authorName = sanitizeName(body?.name)
    const authorBlocked = authorName ? validateContent(authorName, 40, 'nombre') : null
    if (authorBlocked && !authorBlocked.ok) {
      return NextResponse.json({ error: authorBlocked.error }, { status: 400 })
    }

    const admin = await isAdmin()
    const { userId, displayName } = await ensureAnonIdentity(authorName)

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
