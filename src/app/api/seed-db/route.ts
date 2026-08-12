import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { isAdmin } from '@/lib/auth'
import { randomBytes } from 'crypto'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

function genId(prefix = ''): string {
  const ts = Date.now().toString(36)
  const rand = randomBytes(8).toString('hex')
  return `${prefix}${ts}${rand}`
}

/**
 * POST /api/seed-db
 * SOLO ADMIN. Puebla la base de datos con datos de ejemplo.
 * Body: { confirm: "yes" } para confirmar.
 */
export async function POST(req: NextRequest) {
  try {
    // Protegido: solo admin puede poblar la BD
    const admin = await isAdmin()
    if (!admin) {
      return NextResponse.json({ error: 'No autorizado' }, { status: 403 })
    }

    const body = await req.json().catch(() => ({}))
    if (body?.confirm !== 'yes') {
      return NextResponse.json(
        {
          error: 'Confirmación requerida',
          message: 'Envía { "confirm": "yes" } en el body para poblar la BD.',
        },
        { status: 400 },
      )
    }

    const result: any = {
      timestamp: new Date().toISOString(),
      steps: [],
    }

    // Verificar si ya hay datos
    const existing = await db.post.count()
    if (existing > 0 && body?.force !== true) {
      return NextResponse.json({
        message: `Ya hay ${existing} publicaciones. Usa { "confirm": "yes", "force": true } para sobrescribir.`,
        existingCount: existing,
      })
    }

    // Si force=true, borrar todo
    if (existing > 0) {
      await db.vote.deleteMany()
      await db.comment.deleteMany()
      await db.post.deleteMany()
      result.steps.push({ step: 'clearData', status: 'OK' })
    }

    const now = new Date()
    const hour = 60 * 60 * 1000

    // ===== Post del Admin =====
    const adminPost = await db.post.create({
      data: {
        id: genId('cm'),
        author: 'Admin',
        authorId: 'admin',
        isAdmin: true,
        content:
          '¡Bienvenidos a Fun Fun endb! Esta es la primera publicación oficial. Pulgar arriba si te gusta el amarillo.',
        createdAt: new Date(now.getTime() - hour * 3),
        likes: 12,
        dislikes: 0,
      },
    })
    result.steps.push({ step: 'createAdminPost', status: 'OK', id: adminPost.id })

    // Comentarios del admin post
    await db.comment.create({
      data: {
        id: genId('cm'),
        postId: adminPost.id,
        author: 'Admin',
        authorId: 'admin',
        isAdmin: true,
        content: 'Recuerda ser respetuoso en los comentarios. ¡Diviértanse!',
        createdAt: new Date(now.getTime() - hour * 2),
      },
    })
    await db.comment.create({
      data: {
        id: genId('cm'),
        postId: adminPost.id,
        author: 'Anónimo-Curioso-Tigre-42',
        authorId: 'guest_seed_1',
        isAdmin: false,
        content: '¡Me encanta el diseño amarillo!',
        createdAt: new Date(now.getTime() - hour * 1),
      },
    })

    // 12 votos like para admin post
    for (let i = 0; i < 12; i++) {
      await db.vote.create({
        data: {
          id: genId('cm'),
          postId: adminPost.id,
          userId: `seed_voter_admin_${i}`,
          type: 'like',
          createdAt: new Date(now.getTime() - hour * 2 + i * 60000),
        },
      })
    }

    // ===== Post de Carlos =====
    const carlosPost = await db.post.create({
      data: {
        id: genId('cm'),
        author: 'Carlos',
        authorId: 'guest_seed_2',
        isAdmin: false,
        content:
          'Ayer me comí algo raro y hoy amanecí con hambre otra vez. ¿Alguien más le pasa?',
        createdAt: new Date(now.getTime() - hour * 8),
        likes: 5,
        dislikes: 1,
      },
    })
    result.steps.push({ step: 'createCarlosPost', status: 'OK', id: carlosPost.id })

    await db.comment.create({
      data: {
        id: genId('cm'),
        postId: carlosPost.id,
        author: 'Anónimo-Valiente-Loro-7',
        authorId: 'guest_seed_3',
        isAdmin: false,
        content: 'Jajaja a mí todo el tiempo.',
        createdAt: new Date(now.getTime() - hour * 7),
      },
    })

    for (let i = 0; i < 5; i++) {
      await db.vote.create({
        data: {
          id: genId('cm'),
          postId: carlosPost.id,
          userId: `seed_voter_carlos_l_${i}`,
          type: 'like',
        },
      })
    }
    await db.vote.create({
      data: {
        id: genId('cm'),
        postId: carlosPost.id,
        userId: 'seed_voter_carlos_d_1',
        type: 'dislike',
      },
    })

    // ===== Post de Anónimo =====
    const sofiaPost = await db.post.create({
      data: {
        id: genId('cm'),
        author: 'Anónimo-Tranquilo-Búho-13',
        authorId: 'guest_seed_4',
        isAdmin: false,
        content: 'El sol de hoy parece sacado de esta página. Todo amarillo.',
        createdAt: new Date(now.getTime() - hour * 1.5),
        likes: 8,
        dislikes: 2,
      },
    })
    result.steps.push({ step: 'createSofiaPost', status: 'OK', id: sofiaPost.id })

    for (let i = 0; i < 8; i++) {
      await db.vote.create({
        data: {
          id: genId('cm'),
          postId: sofiaPost.id,
          userId: `seed_voter_sofia_l_${i}`,
          type: 'like',
        },
      })
    }
    for (let i = 0; i < 2; i++) {
      await db.vote.create({
        data: {
          id: genId('cm'),
          postId: sofiaPost.id,
          userId: `seed_voter_sofia_d_${i}`,
          type: 'dislike',
        },
      })
    }

    // Conteo final
    result.summary = {
      posts: await db.post.count(),
      comments: await db.comment.count(),
      votes: await db.vote.count(),
    }

    return NextResponse.json(result, { status: 200 })
  } catch (err: any) {
    console.error('POST /api/seed-db error:', err)
    return NextResponse.json(
      {
        error: 'Error al poblar la base de datos',
        debug: err?.message || String(err),
        code: err?.code || 'UNKNOWN',
      },
      { status: 500 },
    )
  }
}
