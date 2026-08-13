import { NextRequest, NextResponse } from 'next/server'
import { checkRateLimit } from '@/lib/security'

export const dynamic = 'force-dynamic'
export const runtime = 'nodejs'

/**
 * POST /api/verify-turnstile
 * Verifica un token de Cloudflare Turnstile contra la API de Cloudflare.
 *
 * Body: { token: string }
 * Respuesta: { success: boolean }
 */
export async function POST(req: NextRequest) {
  try {
    // Rate limit: 30 verificaciones por minuto
    const rl = await checkRateLimit('verify_turnstile', 30, 60_000)
    if (!rl.allowed) {
      return NextResponse.json(
        { success: false, error: 'Demasiadas verificaciones' },
        { status: 429 },
      )
    }

    const body = await req.json().catch(() => ({}))
    const token = (body?.token || '').toString()

    if (!token) {
      return NextResponse.json({ success: false, error: 'Token requerido' }, { status: 400 })
    }

    // Si no hay secret configurado, aceptar (modo dev)
    const secret = process.env.TURNSTILE_SECRET_KEY
    if (!secret) {
      // Modo dev: aceptar siempre
      return NextResponse.json({ success: true, dev: true })
    }

    // Verificar contra Cloudflare
    const formData = new URLSearchParams()
    formData.append('secret', secret)
    formData.append('response', token)

    // IP opcional para mayor seguridad
    const xff = req.headers.get('x-forwarded-for') || req.headers.get('x-real-ip') || ''
    const ip = xff.split(',')[0].trim()
    if (ip) formData.append('remoteip', ip)

    const cfRes = await fetch('https://challenges.cloudflare.com/turnstile/v0/siteverify', {
      method: 'POST',
      body: formData,
    })

    const cfData = await cfRes.json()

    if (cfData.success === true) {
      return NextResponse.json({ success: true })
    }

    return NextResponse.json(
      { success: false, error: 'Verificación fallida', errors: cfData['error-codes'] },
      { status: 400 },
    )
  } catch (err: any) {
    console.error('POST /api/verify-turnstile error:', err)
    return NextResponse.json(
      { success: false, error: 'Error de verificación' },
      { status: 500 },
    )
  }
}
