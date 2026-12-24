package com.funfun.app

import com.funfun.app.util.PowSolver
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.MessageDigest

/**
 * Verifica que el solucionador de PoW implementa EXACTAMENTE el contrato del
 * servidor (server/src/pow.rs): SHA-256(salt || id_ASCII || nonce_le).
 * El vector de referencia se calculó y verificó contra la implementación en
 * Rust; si el algoritmo de la app divergiera, esta prueba falla en CI.
 */
class PowSolverTest {

    // Vector fijado: salt = 00112233445566778899aabbccddeeff,
    // id = "vector-funfun", dificultad = 8 → nonce esperado 142
    // (hash = 00e42e69082e6eeaa23e2014057174a0...).
    @Test
    fun resuelve_el_vector_de_referencia() {
        val nonce = PowSolver.solve("00112233445566778899aabbccddeeff", "vector-funfun", 8)
        assertEquals(142L, nonce)
    }

    @Test
    fun la_solucion_cumple_la_dificultad() {
        val salt = "00112233445566778899aabbccddeeff"
        val id = "vector-funfun"
        val nonce = PowSolver.solve(salt, id, 8)

        val md = MessageDigest.getInstance("SHA-256")
        md.update(salt.chunked(2).map { it.toInt(16).toByte() }.toByteArray())
        md.update(id.toByteArray(Charsets.US_ASCII))
        val nonceBytes = ByteArray(8)
        for (i in 0 until 8) {
            nonceBytes[i] = (nonce shr (8 * i)).toByte()
        }
        md.update(nonceBytes)
        val hash = md.digest()

        assertTrue("el hash debe tener al menos 8 bits de cero", PowSolver.leadingZeroBits(hash) >= 8)
    }

    @Test
    fun los_bits_de_cero_se_cuentan_desde_el_bit_mas_significativo() {
        // 0x00 aporta 8 bits y 0x12 (=00010010) otros 3: total 11.
        assertEquals(11, PowSolver.leadingZeroBits(byteArrayOf(0x00, 0x12, 0x34)))
        // 0x01 aporta 7 bits y CORTA el conteo (primer byte no cero): 7, no 10.
        assertEquals(7, PowSolver.leadingZeroBits(byteArrayOf(0x01, 0x12, 0x34)))
        // El bit más significativo en 1 corta el conteo: 0 bits.
        assertEquals(0, PowSolver.leadingZeroBits(byteArrayOf(0x80.toByte(), 0x12, 0x34)))
        assertEquals(24, PowSolver.leadingZeroBits(byteArrayOf(0, 0, 0)))
    }
}
