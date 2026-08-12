import { NextResponse } from 'next/server'
import { db } from '@/lib/db'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * GET /api/debug
 * Endpoint temporal de diagnóstico para ver qué falla.
 * Borra esta ruta después de arreglar el problema.
 */
export async function GET() {
  const info: any = {
    timestamp: new Date().toISOString(),
    env: {
      hasDatabaseUrl: !!process.env.DATABASE_URL,
      hasDirectUrl: !!process.env.DIRECT_URL,
      hasPostgresUrl: !!process.env.POSTGRES_URL,
      databaseUrlPrefix: process.env.DATABASE_URL?.substring(0, 30) + '...',
      nodeEnv: process.env.NODE_ENV,
    },
    checks: {},
  }

  // Check 1: ¿Existe el modelo Post en Prisma Client?
  try {
    info.checks.prismaClientLoaded = typeof db !== 'undefined'
    info.checks.hasPostModel = typeof db.post === 'object'
    info.checks.postMethods = db.post ? Object.keys(db.post).filter(k => typeof (db.post as any)[k] === 'function') : []
  } catch (e: any) {
    info.checks.prismaClientError = e?.message || String(e)
  }

  // Check 2: ¿Podemos conectar a la BD y hacer una query simple?
  try {
    const result = await db.$queryRaw`SELECT 1 as test`
    info.checks.dbConnection = 'OK'
    info.checks.dbConnectionResult = result
  } catch (e: any) {
    info.checks.dbConnection = 'FAILED'
    info.checks.dbConnectionError = e?.message || String(e)
    info.checks.dbConnectionCode = e?.code
  }

  // Check 3: ¿Podemos hacer findMany en Post?
  try {
    const count = await db.post.count()
    info.checks.postCount = 'OK'
    info.checks.postCountValue = count
  } catch (e: any) {
    info.checks.postCount = 'FAILED'
    info.checks.postCountError = e?.message || String(e)
    info.checks.postCountCode = e?.code
  }

  // Check 4: ¿Qué tablas existen en la BD?
  try {
    const tables = await db.$queryRaw`
      SELECT table_name FROM information_schema.tables
      WHERE table_schema = 'public'
      ORDER BY table_name
    `
    info.checks.tables = tables
  } catch (e: any) {
    info.checks.tablesError = e?.message || String(e)
  }

  // Check 5: ¿Qué columnas tiene la tabla Post?
  try {
    const columns = await db.$queryRaw`
      SELECT column_name, data_type FROM information_schema.columns
      WHERE table_name = 'Post'
      ORDER BY ordinal_position
    `
    info.checks.postColumns = columns
  } catch (e: any) {
    info.checks.postColumnsError = e?.message || String(e)
  }

  return NextResponse.json(info, { status: 200 })
}
