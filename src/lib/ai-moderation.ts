/**
 * Moderación de contenido con Groq AI.
 * Usa el modelo llama-3.3-70b-versatile para clasificar posts.
 *
 * Categorías positivas: achievement, event, gratitude, tip, poll, casual
 * Categorías bloqueadas: bullying, sexual, hate, threat, rumor, spam
 *
 * Si la IA está insegura, retorna 'pending' para revisión manual del admin.
 */

type ModerationResult = {
  decision: 'approved' | 'rejected' | 'pending'
  category: string
  reason?: string
}

const SYSTEM_PROMPT = `Eres un moderador de contenido para una página escolar llamada "Foco ENB" dirigida a estudiantes de 11-17 años en Colombia.

Tu trabajo es clasificar cada mensaje en una categoría y decidir si se publica o no.

CATEGORÍAS ACEPTABLES (approve):
- achievement: logros, victorias, reconocimientos (ej: "Ganamos el partido", "Saqué 5.0")
- event: anuncios de eventos (ej: "Venta de empanadas el viernes")
- gratitude: agradecimientos (ej: "Gracias profe por la clase")
- tip: tips de estudio o consejos (ej: "Para memorizar fechas uso esta técnica")
- poll: encuestas o preguntas (ej: "¿Qué día prefieren para la salida?")
- casual: mensajes casuales positivos, saludos, memes sanos

CATEGORÍAS PROHIBIDAS (reject):
- bullying: insultos, burlas, chismes, expone a alguien
- sexual: contenido sexual, insinuaciones, "se la comió", "se mamó", referencias sexuales
- hate: racismo, homofobia, discriminación
- threat: amenazas de violencia
- rumor: rumores sobre personas específicas
- spam: repetitivo, sin sentido, publicidad

REGLAS CRÍTICAS:
1. Cualquier mención sexual sobre personas = REJECT (sexual)
2. Cualquier insulto dirigido a persona identificada = REJECT (bullying)
3. Mencionar nombres + algo negativo = REJECT (rumor/bullying)
4. Si el mensaje menciona a una persona real + algo que la podría dañar = REJECT
5. Ante la duda, devuelve "pending"

RESPONDE SOLO con un JSON válido, sin markdown, sin explicación:
{"decision":"approved|rejected|pending","category":"achievement|event|gratitude|tip|poll|casual|bullying|sexual|hate|threat|rumor|spam","reason":"breve razón"}`

/**
 * Llama a Groq AI para clasificar un contenido.
 * Si no hay API key configurada, aprueba todo (modo dev).
 */
export async function moderateContent(content: string): Promise<ModerationResult> {
  const apiKey = process.env.GROQ_API_KEY

  // Modo dev: si no hay API key, aprobar todo
  if (!apiKey) {
    return { decision: 'approved', category: 'casual' }
  }

  try {
    const res = await fetch('https://api.groq.com/openai/v1/chat/completions', {
      method: 'POST',
      headers: {
        'Authorization': `Bearer ${apiKey}`,
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        model: 'llama-3.3-70b-versatile',
        messages: [
          { role: 'system', content: SYSTEM_PROMPT },
          { role: 'user', content: content.slice(0, 500) },
        ],
        temperature: 0.1,
        max_tokens: 100,
        response_format: { type: 'json_object' },
      }),
    })

    if (!res.ok) {
      console.error('Groq API error:', res.status, await res.text())
      // En caso de error de API, marcar como pending para revisión manual
      return { decision: 'pending', category: 'casual', reason: 'API error' }
    }

    const data = await res.json()
    const text = data.choices?.[0]?.message?.content || ''

    // Parsear respuesta JSON
    const jsonMatch = text.match(/\{[^}]+\}/)
    if (!jsonMatch) {
      return { decision: 'pending', category: 'casual', reason: 'No JSON parseable' }
    }

    const result = JSON.parse(jsonMatch[0])

    const decision = ['approved', 'rejected', 'pending'].includes(result.decision)
      ? result.decision
      : 'pending'

    return {
      decision: decision as ModerationResult['decision'],
      category: result.category || 'casual',
      reason: result.reason,
    }
  } catch (err) {
    console.error('moderateContent error:', err)
    return { decision: 'pending', category: 'casual', reason: 'Network error' }
  }
}

/**
 * Emoji y etiqueta por categoría.
 */
export const CATEGORY_LABELS: Record<string, { emoji: string; label: string; color: string }> = {
  achievement: { emoji: '🏆', label: 'Logro', color: '#FDD835' },       // amarillo
  event: { emoji: '📅', label: 'Evento', color: '#4CAF50' },            // verde
  gratitude: { emoji: '🙏', label: 'Agradecimiento', color: '#FFFFFF' }, // blanco
  tip: { emoji: '💡', label: 'Tip', color: '#FFC107' },                 // amarillo profundo
  poll: { emoji: '🗳️', label: 'Encuesta', color: '#388E3C' },           // verde oscuro
  casual: { emoji: '💬', label: 'Casual', color: '#FFFDE7' },           // amarillo muy claro
}

export function getCategoryInfo(category: string) {
  return CATEGORY_LABELS[category] || { emoji: '💬', label: 'Mensaje', color: '#6b7280' }
}
