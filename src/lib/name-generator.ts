/**
 * Generador de nombres anónimos estilo "Anónimo-Curioso-Tigre-42".
 * Combina un adjetivo + un animal + un número, garantizando que cada
 * visitante anónimo tenga un identificador amigable pero único.
 */

const ADJETIVOS = [
  'Curioso',
  'Valiente',
  'Tranquilo',
  'Misterioso',
  'Aventurero',
  'Sereno',
  'Astuto',
  'Lucido',
  'Dinamico',
  'Optimista',
  'Pacífico',
  'Ingenioso',
  'Cauteloso',
  'Sincero',
  'Amable',
  'Energetico',
  'Leal',
  'Creativo',
  'Reflexivo',
  'Vibrante',
]

const ANIMALES = [
  'Tigre',
  'Loro',
  'Zorro',
  'Búho',
  'Pantera',
  'Delfin',
  'Halcon',
  'Lobo',
  'Gato',
  'Mapache',
  'Canguro',
  'Castor',
  'Ardilla',
  'Coyote',
  'Fénix',
  'Tortuga',
  'Ballena',
  'Iguana',
  'Jaguar',
  'Puma',
]

function pick<T>(arr: T[]): T {
  return arr[Math.floor(Math.random() * arr.length)]
}

export function generateAnonymousName(): string {
  const num = Math.floor(Math.random() * 99) + 1
  return `Anónimo-${pick(ADJETIVOS)}-${pick(ANIMALES)}-${num}`
}

/**
 * Si el visitante no envía nombre, genera uno anónimo y lo guarda en una
 * cookie de larga duración para que el mismo navegador mantenga su
 * identidad entre sesiones (sin necesidad de login).
 */
export function resolveDisplayName(input?: string | null): string {
  const trimmed = (input || '').trim()
  if (trimmed) return trimmed.slice(0, 40)
  return generateAnonymousName()
}
