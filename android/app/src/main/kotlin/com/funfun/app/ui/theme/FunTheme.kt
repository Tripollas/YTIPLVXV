package com.funfun.app.ui.theme

import androidx.compose.foundation.shape.RectangleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

/** FUN DESIGN R1 — paleta neobrutalista. */
object FunColors {
    val Yellow = Color(0xFFFFDE00)
    val Black = Color(0xFF000000)
    val White = Color(0xFFFFFFFF)
    val Gray = Color(0xFFF1F1F1)
}

private val FunTypography = androidx.compose.material3.Typography(
    displayLarge = TextStyle(
        fontWeight = FontWeight.Black,
        fontSize = 42.sp,
        lineHeight = 44.sp,
        letterSpacing = (-1).sp,
    ),
    displaySmall = TextStyle(
        fontWeight = FontWeight.Black,
        fontSize = 30.sp,
        lineHeight = 33.sp,
    ),
    titleLarge = TextStyle(
        fontWeight = FontWeight.Black,
        fontSize = 24.sp,
        lineHeight = 27.sp,
    ),
    titleMedium = TextStyle(
        fontWeight = FontWeight.Black,
        fontSize = 17.sp,
        lineHeight = 21.sp,
    ),
    bodyLarge = TextStyle(
        fontWeight = FontWeight.Bold,
        fontSize = 16.sp,
        lineHeight = 22.sp,
    ),
    bodyMedium = TextStyle(
        fontWeight = FontWeight.Medium,
        fontSize = 14.sp,
        lineHeight = 19.sp,
    ),
    labelLarge = TextStyle(
        fontWeight = FontWeight.Black,
        fontSize = 14.sp,
        letterSpacing = 1.2.sp,
    ),
    labelMedium = TextStyle(
        fontWeight = FontWeight.Bold,
        fontSize = 12.sp,
        letterSpacing = 0.4.sp,
    ),
    labelSmall = TextStyle(
        fontWeight = FontWeight.Bold,
        fontSize = 11.sp,
        letterSpacing = 0.3.sp,
    ),
)

/**
 * Tema FUN FUN: Jetpack Compose por dentro, neobrutalismo por fuera.
 * Sin esquinas redondeadas, contraste máximo, negro sobre amarillo.
 */
@Composable
fun FunTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = lightColorScheme(
            primary = FunColors.Black,
            onPrimary = FunColors.Yellow,
            secondary = FunColors.Yellow,
            onSecondary = FunColors.Black,
            background = FunColors.Yellow,
            onBackground = FunColors.Black,
            surface = FunColors.White,
            onSurface = FunColors.Black,
            surfaceVariant = FunColors.Gray,
            onSurfaceVariant = FunColors.Black,
            error = FunColors.Black,
            onError = FunColors.Yellow,
        ),
        typography = FunTypography,
        shapes = Shapes(
            extraSmall = RectangleShape,
            small = RectangleShape,
            medium = RectangleShape,
            large = RectangleShape,
            extraLarge = RectangleShape,
        ),
        content = content,
    )
}
