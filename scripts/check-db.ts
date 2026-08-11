import { PrismaClient } from '@prisma/client'
const db = new PrismaClient()
const posts = await db.post.findMany({
  select: { id: true, author: true, likes: true, dislikes: true, _count: { select: { votes: true } } },
})
console.log(JSON.stringify(posts, null, 2))
await db.$disconnect()
