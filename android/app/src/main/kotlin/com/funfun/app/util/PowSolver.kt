package com.funfun.app.util

import java.security.MessageDigest

/**
 * Resuelve la prueba de trabajo (PoW) que el servidor exige para publicar
 * (FUN SECURE R2). El algoritmo está fijado por el servidor (server/src/pow.rs):
 *
 *     SHA-256(salt || challenge_id_ASCII || nonce_little_endian_u64)
 *
 * y la solución es el primer nonce cuyo hash empieza con [difficultyBits]
 * bits en cero. Para la dificultad por defecto (16) tarda menos de un
 * segundo en un móvil; para alguien que quiere publicar miles de mensajes
 * por segundo se vuelve inviable. Verificar en el servidor cuesta un hash.
 */
object PowSolver {

    /** Encuentra el nonce que satisface la dificultad. */
    fun solve(saltHex: String, challengeId: String, difficultyBits: Int): Long {
        require(difficultyBits in 1..32) { "dificultad fuera de rango: $difficultyBits" }
        val salt = saltHex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()
        val idBytes = challengeId.toByteArray(Charsets.US_ASCII)
        val md = MessageDigest.getInstance("SHA-256")
        var nonce = 0L
        while (true) {
            md.update(salt)
            md.update(idBytes)
            val nonceBytes = ByteArray(8)
            for (i in 0 until 8) {
                nonceBytes[i] = (nonce shr (8 * i)).toByte()
            }
            md.update(nonceBytes)
            if (leadingZeroBits(md.digest()) >= difficultyBits) return nonce
            nonce++
        }
    }

    /** Bits de cero iniciales del hash, desde el bit más significativo. */
    fun leadingZeroBits(hash: ByteArray): Int {
        var bits = 0
        for (b in hash) {
            if (b.toInt() == 0) {
                bits += 8
            } else {
                bits += Integer.numberOfLeadingZeros(b.toInt() and 0xFF) - 24
                break
            }
        }
        return bits
    }
}
