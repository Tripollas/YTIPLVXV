import { NextRequest, NextResponse } from 'next/server'
import { db } from '@/lib/db'
import { isAdmin } from '@/lib/auth'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * POST /api/setup-db
 * SOLO ADMIN. Crea las tablas en la base de datos Neon.
 * Body: { confirm: "yes" } para confirmar la creación.
 */
export async function POST(req: NextRequest) {
  try {
    // Protegido: solo admin puede crear tablas
    const admin = await isAdmin()
    if (!admin) {
      return NextResponse.json({ error: 'No autorizado' }, { status: 403 })
    }

    const body = await req.json().catch(() => ({}))
    if (body?.confirm !== 'yes') {
      return NextResponse.json(
        {
          error: 'Confirmación requerida',
          message: 'Envía { "confirm": "yes" } en el body para crear las tablas.',
        },
        { status: 400 },
      )
    }

    const result: any = {
      timestamp: new Date().toISOString(),
      steps: [],
    }

    // Paso 1: Crear tabla Post
    try {
      await db.$executeRaw`
        CREATE TABLE IF NOT EXISTS "Post" (
          id TEXT PRIMARY KEY,
          author TEXT NOT NULL,
          "authorId" TEXT NOT NULL,
          "isAdmin" BOOLEAN NOT NULL DEFAULT FALSE,
          content TEXT NOT NULL,
          category TEXT NOT NULL DEFAULT 'casual',
          status TEXT NOT NULL DEFAULT 'approved',
          "modReason" TEXT,
          "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
          "updatedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
          likes INTEGER NOT NULL DEFAULT 0,
          dislikes INTEGER NOT NULL DEFAULT 0,
          "reportCount" INTEGER NOT NULL DEFAULT 0
        )
      `
      result.steps.push({ step: 'createPostTable', status: 'OK' })
    } catch (e: any) {
      result.steps.push({ step: 'createPostTable', status: 'FAILED', error: e?.message })
    }

    // Paso 1b: Agregar columnas nuevas si la tabla ya existía
    try {
      await db.$executeRaw`ALTER TABLE "Post" ADD COLUMN IF NOT EXISTS category TEXT NOT NULL DEFAULT 'casual'`
      await db.$executeRaw`ALTER TABLE "Post" ADD COLUMN IF NOT EXISTS status TEXT NOT NULL DEFAULT 'approved'`
      await db.$executeRaw`ALTER TABLE "Post" ADD COLUMN IF NOT EXISTS "modReason" TEXT`
      await db.$executeRaw`ALTER TABLE "Post" ADD COLUMN IF NOT EXISTS "reportCount" INTEGER NOT NULL DEFAULT 0`
      result.steps.push({ step: 'alterPostTable', status: 'OK' })
    } catch (e: any) {
      result.steps.push({ step: 'alterPostTable', status: 'FAILED', error: e?.message })
    }

    // Paso 2: Crear tabla Comment
    try {
      await db.$executeRaw`
        CREATE TABLE IF NOT EXISTS "Comment" (
          id TEXT PRIMARY KEY,
          "postId" TEXT NOT NULL,
          author TEXT NOT NULL,
          "authorId" TEXT NOT NULL,
          "isAdmin" BOOLEAN NOT NULL DEFAULT FALSE,
          content TEXT NOT NULL,
          "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
          CONSTRAINT "Comment_postId_fkey"
            FOREIGN KEY ("postId") REFERENCES "Post"(id) ON DELETE CASCADE
        )
      `
      result.steps.push({ step: 'createCommentTable', status: 'OK' })
    } catch (e: any) {
      result.steps.push({ step: 'createCommentTable', status: 'FAILED', error: e?.message })
    }

    // Paso 3: Crear tabla Vote
    try {
      await db.$executeRaw`
        CREATE TABLE IF NOT EXISTS "Vote" (
          id TEXT PRIMARY KEY,
          "postId" TEXT NOT NULL,
          "userId" TEXT NOT NULL,
          type TEXT NOT NULL,
          "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
          CONSTRAINT "Vote_postId_fkey"
            FOREIGN KEY ("postId") REFERENCES "Post"(id) ON DELETE CASCADE,
          CONSTRAINT "Vote_postId_userId_key"
            UNIQUE ("postId", "userId")
        )
      `
      result.steps.push({ step: 'createVoteTable', status: 'OK' })
    } catch (e: any) {
      result.steps.push({ step: 'createVoteTable', status: 'FAILED', error: e?.message })
    }

    // Paso 3b: Crear tabla Announcement
    try {
      await db.$executeRaw`
        CREATE TABLE IF NOT EXISTS "Announcement" (
          id TEXT PRIMARY KEY,
          content TEXT NOT NULL,
          active BOOLEAN NOT NULL DEFAULT TRUE,
          "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
          "updatedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP
        )
      `
      result.steps.push({ step: 'createAnnouncementTable', status: 'OK' })
    } catch (e: any) {
      result.steps.push({ step: 'createAnnouncementTable', status: 'FAILED', error: e?.message })
    }

    // Paso 3c: Crear tabla Notification
    try {
      await db.$executeRaw`
        CREATE TABLE IF NOT EXISTS "Notification" (
          id TEXT PRIMARY KEY,
          "userId" TEXT NOT NULL,
          "postId" TEXT NOT NULL,
          "commentId" TEXT,
          "actorName" TEXT NOT NULL,
          read BOOLEAN NOT NULL DEFAULT FALSE,
          "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP
        )
      `
      result.steps.push({ step: 'createNotificationTable', status: 'OK' })
    } catch (e: any) {
      result.steps.push({ step: 'createNotificationTable', status: 'FAILED', error: e?.message })
    }

    // Paso 3d: Crear tabla Report (nueva para Foco ENB)
    try {
      await db.$executeRaw`
        CREATE TABLE IF NOT EXISTS "Report" (
          id TEXT PRIMARY KEY,
          "postId" TEXT NOT NULL,
          "reporterId" TEXT NOT NULL,
          reason TEXT NOT NULL,
          details TEXT,
          status TEXT NOT NULL DEFAULT 'pending',
          "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
          CONSTRAINT "Report_postId_fkey"
            FOREIGN KEY ("postId") REFERENCES "Post"(id) ON DELETE CASCADE
        )
      `
      result.steps.push({ step: 'createReportTable', status: 'OK' })
    } catch (e: any) {
      result.steps.push({ step: 'createReportTable', status: 'FAILED', error: e?.message })
    }

    // Paso 4: Crear índices
    try {
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Post_createdAt_idx" ON "Post"("createdAt")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Post_isAdmin_idx" ON "Post"("isAdmin")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Post_likes_idx" ON "Post"("likes")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Post_status_idx" ON "Post"("status")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Post_category_idx" ON "Post"("category")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Comment_postId_idx" ON "Comment"("postId")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Comment_createdAt_idx" ON "Comment"("createdAt")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Vote_postId_idx" ON "Vote"("postId")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Announcement_active_idx" ON "Announcement"("active")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Notification_userId_read_idx" ON "Notification"("userId", "read")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Notification_createdAt_idx" ON "Notification"("createdAt")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Report_postId_idx" ON "Report"("postId")`
      await db.$executeRaw`CREATE INDEX IF NOT EXISTS "Report_status_idx" ON "Report"("status")`
      result.steps.push({ step: 'createIndexes', status: 'OK' })
    } catch (e: any) {
      result.steps.push({ step: 'createIndexes', status: 'FAILED', error: e?.message })
    }

    // Paso 5: Verificar tablas creadas
    try {
      const tables = await db.$queryRaw`
        SELECT table_name FROM information_schema.tables
        WHERE table_schema = 'public'
        ORDER BY table_name
      `
      result.tables = tables
      result.tableCount = Array.isArray(tables) ? tables.length : 0
    } catch (e: any) {
      result.tablesError = e?.message
    }

    return NextResponse.json(result, { status: 200 })
  } catch (err: any) {
    console.error('POST /api/setup-db error:', err)
    return NextResponse.json(
      {
        error: 'Error al crear las tablas',
        debug: err?.message || String(err),
        code: err?.code || 'UNKNOWN',
      },
      { status: 500 },
    )
  }
}

/**
 * GET /api/setup-db
 * SOLO ADMIN. Muestra información sobre el estado de las tablas.
 */
export async function GET() {
  try {
    const admin = await isAdmin()
    if (!admin) {
      return NextResponse.json({ error: 'No autorizado' }, { status: 403 })
    }

    const tables = await db.$queryRaw`
      SELECT table_name FROM information_schema.tables
      WHERE table_schema = 'public'
      ORDER BY table_name
    `
    return NextResponse.json({
      tables,
      tableCount: Array.isArray(tables) ? tables.length : 0,
    })
  } catch (err: any) {
    return NextResponse.json(
      { error: 'Error' },
      { status: 500 },
    )
  }
}
