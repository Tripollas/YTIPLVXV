import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { ensureAnonIdentity } from '@/lib/identity'
import { isAdmin } from '@/lib/auth'
import { sanitizeText, sanitizeName, checkRateLimit } from '@/lib/security'
import { validateContent } from '@/lib/banned-words'
import { moderateContent } from '@/lib/ai-moderation'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

async function verifyTurnstile(token: string | undefined): Promise<boolean> {
  const secret = process.env.TURNSTILE_SECRET_KEY
  if (!secret) return true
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
type FilterOption = 'all' | 'achievement' | 'event' | 'gratitude' | 'tip' | 'poll' | 'casual'

const VALID_SORTS: SortOption[] = ['newest', 'oldest', 'most_liked', 'least_liked', 'most_commented']
const VALID_FILTERS: FilterOption[] = ['all', 'achievement', 'event', 'gratitude', 'tip', 'poll', 'casual']

function parseSort(input: string | null): SortOption {
  const v = (input || 'newest') as SortOption
  return VALID_SORTS.includes(v) ? v : 'newest'
}

function parseFilter(input: string | null): FilterOption {
  const v = (input || 'all') as FilterOption
  return VALID_FILTERS.includes(v) ? v : 'all'
}

function buildOrderBy(sort: SortOption) {
  const orderBy: any[] = [{ isAdmin: 'desc' }]
  switch (sort) {
    case 'newest': orderBy.push({ createdAt: 'desc' }); break
    case 'oldest': orderBy.push({ createdAt: 'asc' }); break
    case 'most_liked': orderBy.push({ likes: 'desc' }); break
    case 'least_liked': orderBy.push({ likes: 'asc' }); break
    case 'most_commented': orderBy.push({ comments: { _count: 'desc' } }); break
  }
  return orderBy
}

function buildWhere(filter: FilterOption, status?: string, admin?: boolean) {
  const where: any = {}

  // Filtro de estado:
  // - Si admin pide 'pending' o 'rejected' → mostrar esos
  // - Si no admin → mostrar solo 'approved'
  if (status && admin) {
    where.status = status
  } else {
    where.status = 'approved'
  }

  if (filter !== 'all') {
    where.category = filter
  }
  return where
}

/**
 * GET /api/posts?sort=...&filter=...&search=...&status=pending
 */
export async function GET(req: NextRequest) {
  try {
    const url = new URL(req.url)
    const sort = parseSort(url.searchParams.get('sort'))
    const filter = parseFilter(url.searchParams.get('filter'))
    const search = sanitizeText(url.searchParams.get('search'), 100)
    const status = url.searchParams.get('status') || undefined

    const admin = await isAdmin()

    const where: any = buildWhere(filter, status, admin)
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
      },
    })

    return NextResponse.json({ posts, count: posts.length })
  } catch (err: any) {
    console.error('GET /api/posts error:', err)
    return NextResponse.json(
      { error: 'No se pudieron cargar las publicaciones', debug: err?.message },
      { status: 500 },
    )
  }
}

/**
 * POST /api/posts
 * Body: { content, name?, turnstileToken? }
 */
export async function POST(req: NextRequest) {
  try {
    const rl = await checkRateLimit('create_post', 5, 60_000)
    if (!rl.allowed) {
      return NextResponse.json({ error: 'Demasiadas publicaciones. Espera un minuto.' }, { status: 429 })
    }

    const body = await req.json().catch(() => ({}))

    const turnstileOk = await verifyTurnstile(body?.turnstileToken)
    if (!turnstileOk) {
      return NextResponse.json({ error: 'Verificación anti-bot fallida.' }, { status: 403 })
    }

    const validation = validateContent(body?.content, 280, 'contenido')
    if (!validation.ok) {
      return NextResponse.json({ error: validation.error }, { status: 400 })
    }
    const content = validation.content

    const authorName = sanitizeName(body?.name)
    const authorBlocked = authorName ? validateContent(authorName, 40, 'nombre') : null
    if (authorBlocked && !authorBlocked.ok) {
      return NextResponse.json({ error: authorBlocked.error }, { status: 400 })
    }

    const admin = await isAdmin()
    const { userId, displayName } = await ensureAnonIdentity(authorName)

    // 🤖 Moderación con IA
    const moderation = await moderateContent(content)

    // El admin siempre se aprueba (confianza)
    const finalStatus = admin ? 'approved' : moderation.decision
    const finalCategory = admin ? 'casual' : moderation.category

    const post = await db.post.create({
      data: {
        author: admin ? 'Admin' : displayName,
        authorId: admin ? 'admin' : userId,
        isAdmin: admin,
        content,
        category: finalCategory,
        status: finalStatus,
        modReason: moderation.reason,
      },
      include: { comments: true },
    })

    return NextResponse.json({
      post,
      moderation: finalStatus,
      category: finalCategory,
    }, { status: 201 })
  } catch (err: any) {
    console.error('POST /api/posts error:', err)
    return NextResponse.json(
      { error: 'No se pudo crear la publicación', debug: err?.message },
      { status: 500 },
    )
  }
}
