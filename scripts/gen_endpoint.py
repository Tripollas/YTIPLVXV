#!/usr/bin/env python3
"""Genera android/app/.../data/Endpoint.kt con la URL del servidor codificada.

La dirección NO viaja como cadena literal en el binario: se reconstruye en
runtime desde fragmentos enteros codificados (XOR + afin). Así `strings` del
APK no revela el host (ojo: TLS/SNI lo revela a un observador de red — eso
es inevitable y está documentado en docs/SECURITY.md).

Uso:
    python3 scripts/gen_endpoint.py https://ytiplvxv.onrender.com
"""

import sys
from pathlib import Path

TEMPLATE = '''package com.funfun.app.data

/**
 * Punto de entrada del servidor para builds de RELEASE.
 *
 * La dirección NO está como cadena literal: se reconstruye en ejecución
 * desde fragmentos enteros codificados para que no aparezca en el binario
 * (ni en `strings` ni en un decompilador sin ejecutar código).
 *
 * Para cambiar la URL del servidor NO edites este archivo a mano:
 *     python3 scripts/gen_endpoint.py https://NUEVO-HOST.onrender.com
 *
 * Nota honesta de seguridad: esto es ofuscación, no criptografía. Oculta
 * la dirección de curiosos con un descompilador; un observador de la red
 * del dispositivo siempre puede ver el host por TLS/SNI.
 */
internal object Endpoint {{

    private val f1 = intArrayOf({F1})
    private val f2 = intArrayOf({F2})
    private val f3 = intArrayOf({F3})

    fun base(): String = "https://" + mix(f1) + mix(f2) + mix(f3)

    private fun mix(f: IntArray): String {{
        val out = StringBuilder(f.size)
        var i = 0
        while (i < f.size) {{
            out.append((((f[i] xor 0x5A) - 13) / 7).toChar())
            i++
        }}
        return out.toString()
    }}
}}
'''


def enc(s: str) -> list[int]:
    # e = (c * 7 + 13) XOR 0x5A ; el decodificador inverso vive arriba.
    return [(ord(c) * 7 + 13) ^ 0x5A for c in s]


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 1
    url = sys.argv[1].strip().rstrip("/")
    if not url.startswith("https://"):
        print("La URL debe empezar por https://")
        return 1
    host = url[len("https://"):]
    if "/" in host or ":" in host:
        print("Solo se soporta host HTTPS sin ruta ni puerto")
        return 1

    n = len(host)
    a, b = n // 3, (2 * n) // 3
    parts = (host[:a], host[a:b], host[b:])

    kotlin = TEMPLATE.format(
        F1=", ".join(str(v) for v in enc(parts[0])),
        F2=", ".join(str(v) for v in enc(parts[1])),
        F3=", ".join(str(v) for v in enc(parts[2])),
    )

    out = (
        Path(__file__).resolve().parent.parent
        / "android/app/src/main/kotlin/com/funfun/app/data/Endpoint.kt"
    )
    out.write_text(kotlin, encoding="utf-8")
    print(f"Generado {out} para {url} ({n} caracteres de host, 3 fragmentos)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
