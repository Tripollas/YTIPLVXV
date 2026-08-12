/**
 * Setup para producción: crea las tablas en Neon y puebla con datos de ejemplo.
 *
 * Uso:
 *   DATABASE_URL="postgresql://neondb_owner:..." bun run scripts/setup-prod.ts
 *
 * O si tienes un .env con DATABASE_URL apuntando a Neon:
 *   bun run scripts/setup-prod.ts
 */
import { PrismaClient } from '@prisma/client'

const db = new PrismaClient()

async function main() {
  console.log('🚀 Conectando a la base de datos de producción...')

  // Verificar conexión
  await db.$queryRaw`SELECT 1`
  console.log('✅ Conexión exitosa')

  console.log('📋 Creando tablas (db push)...')
  // Las tablas se crean con `prisma db push`, pero también podemos hacerlo desde aquí
  // usando SQL directo como alternativa. Aquí dejamos que Prisma lo haga.
  console.log('   → Ejecuta: bun run db:push')
  console.log('   (esto creará las tablas Post, Comment, Vote)')

  console.log('')
  console.log('🌱 Verificando si ya hay datos...')
  const count = await db.post.count()
  if (count > 0) {
    console.log(`   Ya hay ${count} publicaciones. Saltando seed.`)
    return
  }

  console.log('🌱 Poblando con datos de ejemplo...')
  const now = Date.now()
  const hour = 1000 * 60 * 60

  const adminPost = await db.post.create({
    data: {
      author: 'Admin',
      authorId: 'admin',
      isAdmin: true,
      content:
        '¡Bienvenidos a Fun Fun endb! Esta es la primera publicación oficial. Pulgar arriba si te gusta el amarillo.',
      createdAt: new Date(now - hour * 3),
      comments: {
        create: [
          {
            author: 'Admin',
            authorId: 'admin',
            isAdmin: true,
            content: 'Recuerda ser respetuoso en los comentarios. ¡Diviértanse!',
            createdAt: new Date(now - hour * 2),
          },
          {
            author: 'Anónimo-Curioso-Tigre-42',
            authorId: 'guest_seed_1',
            isAdmin: false,
            content: '¡Me encanta el diseño amarillo!',
            createdAt: new Date(now - hour * 1),
          },
        ],
      },
    },
  })
  for (let i = 0; i < 12; i++) {
    await db.vote.create({
      data: {
        postId: adminPost.id,
        userId: `seed_voter_admin_${i}`,
        type: 'like',
        createdAt: new Date(now - hour * 2 + i * 60000),
      },
    })
  }

  const carlosPost = await db.post.create({
    data: {
      author: 'Carlos',
      authorId: 'guest_seed_2',
      isAdmin: false,
      content: 'Ayer me comí algo raro y hoy amanecí con hambre otra vez. ¿Alguien más le pasa?',
      createdAt: new Date(now - hour * 8),
      comments: {
        create: [
          {
            author: 'Anónimo-Valiente-Loro-7',
            authorId: 'guest_seed_3',
            isAdmin: false,
            content: 'Jajaja a mí todo el tiempo.',
            createdAt: new Date(now - hour * 7),
          },
        ],
      },
    },
  })
  for (let i = 0; i < 5; i++) {
    await db.vote.create({
      data: { postId: carlosPost.id, userId: `seed_voter_carlos_l_${i}`, type: 'like' },
    })
  }
  await db.vote.create({
    data: { postId: carlosPost.id, userId: 'seed_voter_carlos_d_1', type: 'dislike' },
  })

  const sofiaPost = await db.post.create({
    data: {
      author: 'Anónimo-Tranquilo-Búho-13',
      authorId: 'guest_seed_4',
      isAdmin: false,
      content: 'El sol de hoy parece sacado de esta página. Todo amarillo.',
      createdAt: new Date(now - hour * 1.5),
    },
  })
  for (let i = 0; i < 8; i++) {
    await db.vote.create({
      data: { postId: sofiaPost.id, userId: `seed_voter_sofia_l_${i}`, type: 'like' },
    })
  }
  for (let i = 0; i < 2; i++) {
    await db.vote.create({
      data: { postId: sofiaPost.id, userId: `seed_voter_sofia_d_${i}`, type: 'dislike' },
    })
  }

  console.log('✅ ¡Setup completo!')
  console.log(`   - 3 publicaciones creadas`)
  console.log(`   - 3 comentarios`);
  console.log(`   - 28 votos`);
}

main()
  .catch((e) => {
    console.error('❌ Error en setup:', e)
    process.exit(1)
  })
  .finally(async () => {
    await db.$disconnect()
  })
