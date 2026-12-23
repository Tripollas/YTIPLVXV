package com.funfun.app.ui.components

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.funfun.app.ui.theme.FunColors

/** Estados de ánimo de la mascota. */
enum class SmileyMood { HAPPY, SURPRISED, SAD, LOADING }

/**
 * FUN SMILEY R1 — mascota brutalista dibujada 100% en Canvas (sin vídeos ni
 * archivos pesados). Parpadeo, mirada inquieta y expresiones según el estado.
 *
 * Con `reducedMotion` se desactivan las animaciones continuas
 * (accesibilidad / preferencias de movimiento reducido del sistema).
 */
@Composable
fun FunSmiley(
    modifier: Modifier = Modifier,
    size: Dp = 96.dp,
    mood: SmileyMood = SmileyMood.HAPPY,
    reducedMotion: Boolean = false,
) {
    val blinkTransition = rememberInfiniteTransition(label = "blink")
    val blink by blinkTransition.animateFloat(
        initialValue = 1f,
        targetValue = 1f,
        // InfiniteTransition exige InfiniteRepeatableSpec en ambas ramas.
        animationSpec = if (reducedMotion) {
            infiniteRepeatable(tween(1000))
        } else {
            infiniteRepeatable(
                keyframes {
                    durationMillis = 3400
                    1f at 0
                    1f at 2350
                    0.06f at 2500
                    1f at 2650
                    1f at 3400
                },
            )
        },
        label = "blink",
    )

    val wander by blinkTransition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = if (reducedMotion) {
            infiniteRepeatable(tween(1000, easing = LinearEasing), RepeatMode.Reverse)
        } else {
            infiniteRepeatable(tween(5200, easing = LinearEasing), RepeatMode.Reverse)
        },
        label = "wander",
    )

    val spin by blinkTransition.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = if (reducedMotion) {
            infiniteRepeatable(tween(1000, easing = LinearEasing))
        } else {
            infiniteRepeatable(tween(1400, easing = LinearEasing))
        },
        label = "spin",
    )

    Canvas(modifier = modifier) {
        val d = this.size
        val r = d.minDimension / 2f
        val center = Offset(d.width / 2f, d.height / 2f)
        val stroke = Stroke(width = (d.width * 0.045f).coerceAtLeast(2.dp.toPx()))

        fun face(block: () -> Unit) {
            if (mood == SmileyMood.LOADING && !reducedMotion) {
                rotate(degrees = spin, pivot = center) { block() }
            } else {
                block()
            }
        }

        face {
            // Cara
            drawCircle(color = FunColors.Yellow, radius = r, center = center)
            drawCircle(color = FunColors.Black, radius = r, center = center, style = stroke)

            // Ojos (se cierran al parpadear; mirada que deambula)
            val eyeY = center.y - r * 0.22f
            val eyeDx = r * 0.30f
            val wanderX = (wander - 0.5f) * r * 0.10f
            val eyeR = r * 0.09f * blink
            if (eyeR > 0.5f) {
                drawCircle(FunColors.Black, eyeR, Offset(center.x - eyeDx + wanderX, eyeY))
                drawCircle(FunColors.Black, eyeR, Offset(center.x + eyeDx + wanderX, eyeY))
            } else {
                // párpados: líneas horizontales
                val lineW = r * 0.16f
                drawLine(
                    FunColors.Black,
                    Offset(center.x - eyeDx - lineW / 2 + wanderX, eyeY),
                    Offset(center.x - eyeDx + lineW / 2 + wanderX, eyeY),
                    strokeWidth = stroke.width,
                )
                drawLine(
                    FunColors.Black,
                    Offset(center.x + eyeDx - lineW / 2 + wanderX, eyeY),
                    Offset(center.x + eyeDx + lineW / 2 + wanderX, eyeY),
                    strokeWidth = stroke.width,
                )
            }

            // Boca según el ánimo
            val mouth = Path()
            val mw = r * 0.62f
            val my = center.y + r * 0.28f
            when (mood) {
                SmileyMood.HAPPY, SmileyMood.LOADING -> {
                    mouth.moveTo(center.x - mw / 2, my - r * 0.08f)
                    mouth.quadraticBezierTo(center.x, my + r * 0.24f, center.x + mw / 2, my - r * 0.08f)
                }
                SmileyMood.SAD -> {
                    mouth.moveTo(center.x - mw / 2, my + r * 0.06f)
                    mouth.quadraticBezierTo(center.x, my - r * 0.22f, center.x + mw / 2, my + r * 0.06f)
                }
                SmileyMood.SURPRISED -> {
                    drawCircle(
                        color = FunColors.Black,
                        radius = r * 0.14f,
                        center = Offset(center.x, my),
                        style = stroke,
                    )
                }
            }
            if (mood != SmileyMood.SURPRISED) {
                drawPath(mouth, FunColors.Black, style = Stroke(width = stroke.width, cap = StrokeCap.Round))
            }
        }
    }
}
