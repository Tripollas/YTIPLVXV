package com.funfun.app.data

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
internal object Endpoint {

    private val f1 = intArrayOf(774, 867, 694, 839, 859, 797, 783)
    private val f2 = intArrayOf(797, 277, 844, 853, 881, 650, 853)
    private val f3 = intArrayOf(659, 650, 881, 277, 664, 844, 850)

    fun base(): String = "https://" + mix(f1) + mix(f2) + mix(f3)

    private fun mix(f: IntArray): String {
        val out = StringBuilder(f.size)
        var i = 0
        while (i < f.size) {
            out.append((((f[i] xor 0x5A) - 13) / 7).toChar())
            i++
        }
        return out.toString()
    }
}
