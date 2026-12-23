package com.funfun.app

import com.funfun.app.util.funRelativeTime
import org.junit.Assert.assertEquals
import org.junit.Test

class FunUtilsTest {

    @Test
    fun `menos de un minuto es ahora`() {
        val now = 1_000_000L
        assertEquals("ahora", funRelativeTime(now - 30, now))
    }

    @Test
    fun `minutos y horas se formatean`() {
        val now = 1_000_000L
        assertEquals("hace 5 min", funRelativeTime(now - 5 * 60, now))
        assertEquals("hace 3 h", funRelativeTime(now - 3 * 3600, now))
        assertEquals("hace 2 d", funRelativeTime(now - 2 * 86_400, now))
    }

    @Test
    fun `fechas futuras no rompen`() {
        val now = 1_000_000L
        assertEquals("ahora", funRelativeTime(now + 9999, now))
    }
}
