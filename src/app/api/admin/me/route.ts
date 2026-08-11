import { NextResponse } from 'next/server'
import { isAdmin } from '@/lib/auth'

export const dynamic = 'force-dynamic'

/**
 * GET /api/admin/me
 * Devuelve si la sesión actual es admin.
 */
export async function GET() {
  return NextResponse.json({ isAdmin: await isAdmin() })
}
