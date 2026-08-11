/**
 * Seed para Fun Fun endb.
 * Puebla la base de datos con publicaciones y comentarios de ejemplo.
 * Ejecutar con: bun run /home/z/my-project/scripts/seed.ts
 */
import { PrismaClient } from '@prisma/client'

const db = new PrismaClient()

async function main() {
  console.log('🌱 Limpiando base de datos...')
  await db.vote.deleteMany()
  await db.comment.deleteMany()
  await db.post.deleteMany()

  console.log('🌱 Creando publicaciones de ejemplo...')

  const now = Date.now()
  const hour = 1000 * 60 * 60

  // Publicación del admin (siempre aparece primero)
  const adminPost = await db.post.create({
    data: {
      author: 'Admin',
      authorId: 'admin',
      isAdmin: true,
      content:
        '¡Bienvenidos a Fun Fun endb! Esta es la primera publicación oficial. Pulgar arriba si te gusta el amarillo.',
      likes: 12,
      dislikes: 0,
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

  // Crear votos reales para que coincidan con los contadores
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

  // Publicación de un usuario
  const carlosPost = await db.post.create({
    data: {
      author: 'Carlos',
      authorId: 'guest_seed_2',
      isAdmin: false,
      content:
        'Ayer me comí algo raro y hoy amanecí con hambre otra vez. ¿Alguien más le pasa?',
      likes: 5,
      dislikes: 1,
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

  // Otra publicación
  const sofiaPost = await db.post.create({
    data: {
      author: 'Anónimo-Tranquilo-Búho-13',
      authorId: 'guest_seed_4',
      isAdmin: false,
      content: 'El sol de hoy parece sacado de esta página. Todo amarillo.',
      likes: 8,
      dislikes: 2,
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

  console.log('✅ Seed completo. Admin post id:', adminPost.id)
}

main()
  .catch((e) => {
    console.error('❌ Error en seed:', e)
    process.exit(1)
  })
  .finally(async () => {
    await db.$disconnect()
  })
