package com.funfun.app.ui.components

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ThumbUp
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.funfun.app.data.PostUi
import com.funfun.app.ui.theme.FunColors

/** Sombra negra sólida y desplazada (nada de blur). FUN MOTION R1. */
fun Modifier.funShadow(offset: Dp = 6.dp): Modifier = drawBehind {
    val o = offset.toPx()
    drawRect(color = Color.Black, topLeft = Offset(o, o), size = size)
}

/**
 * Botón brutalista: rectángulo, borde negro grueso, sombra sólida que se
 * desplaza y el botón "se hunde" al presionar.
 */
@Composable
fun FunButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    variant: FunButtonVariant = FunButtonVariant.YELLOW,
    pressedHaptics: Boolean = false,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val shift by animateDpAsState(if (pressed) 2.dp else 0.dp, label = "pressShift")
    val shadow by animateDpAsState(if (pressed) 3.dp else 6.dp, label = "pressShadow")

    val bg = when (variant) {
        FunButtonVariant.YELLOW -> FunColors.Yellow
        FunButtonVariant.BLACK -> FunColors.Black
        FunButtonVariant.WHITE -> FunColors.White
        FunButtonVariant.GRAY -> FunColors.Gray
    }
    val fg = if (variant == FunButtonVariant.BLACK) FunColors.Yellow else FunColors.Black

    Box(
        modifier = modifier
            .funShadow(if (enabled) shadow else 0.dp)
            .offset(x = shift, y = shift)
            .background(if (enabled) bg else FunColors.Gray)
            .border(3.dp, FunColors.Black)
            .clickable(
                interactionSource = interaction,
                indication = null,
                enabled = enabled,
                onClick = onClick,
            )
            .padding(horizontal = 16.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text.uppercase(),
            style = MaterialTheme.typography.labelLarge,
            color = fg,
        )
    }
}

enum class FunButtonVariant { YELLOW, BLACK, WHITE, GRAY }

/** Tarjeta blanca con borde negro grueso y sombra desplazada. */
@Composable
fun FunCard(
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Box(
        modifier = modifier
            .funShadow(6.dp)
            .background(FunColors.White)
            .border(3.dp, FunColors.Black),
    ) {
        Column(Modifier.padding(12.dp)) { content() }
    }
}

/** Avatar cuadrado generado con la inicial del nombre. */
@Composable
fun FunAvatar(name: String, size: Dp = 44.dp, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .size(size)
            .background(FunColors.Yellow)
            .border(3.dp, FunColors.Black),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = name.trim().take(1).uppercase().ifEmpty { "?" },
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.Black,
        )
    }
}

/** Campo de texto brutalista: caja gris con borde negro, sin decoración. */
@Composable
fun FunTextField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    minLines: Int = 1,
    maxLines: Int = 4,
    enabled: Boolean = true,
) {
    Box(
        modifier = modifier
            .background(FunColors.Gray)
            .border(3.dp, FunColors.Black)
            .padding(horizontal = 12.dp, vertical = 8.dp),
    ) {
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            enabled = enabled,
            minLines = minLines,
            maxLines = maxLines,
            textStyle = MaterialTheme.typography.bodyLarge.copy(color = FunColors.Black),
            cursorBrush = SolidColor(FunColors.Black),
            decorationBox = { inner ->
                if (value.isEmpty()) {
                    Text(
                        text = placeholder,
                        style = MaterialTheme.typography.bodyLarge,
                        color = Color(0xFF888888),
                        maxLines = 1,
                    )
                }
                inner()
            },
        )
    }
}

/** Contador de conectados: punto negro + número. */
@Composable
fun OnlineChip(count: Int, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .background(FunColors.White)
            .border(2.dp, FunColors.Black)
            .padding(horizontal = 8.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(Modifier.size(8.dp).background(FunColors.Black))
        Text(
            text = "$count conectados",
            style = MaterialTheme.typography.labelSmall,
        )
    }
}

/** Indicador de carga personalizado: tres cuadrados negros que saltan. */
@Composable
fun FunLoading(modifier: Modifier = Modifier, reducedMotion: Boolean = false) {
    val transition = rememberInfiniteTransition(label = "loading")
    val phase by transition.animateFloat(
        initialValue = 0f,
        targetValue = 3f,
        animationSpec = infiniteRepeatable(
            tween(900),
        ),
        label = "phase",
    )
    Row(modifier = modifier, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        repeat(3) { index ->
            val up = if (reducedMotion) 0.dp else {
                val d = ((phase - index + 3f) % 3f)
                if (d < 1f) (d * 8).dp else 0.dp
            }
            Box(
                Modifier
                    .offset(y = -up)
                    .size(10.dp)
                    .background(FunColors.Black),
            )
        }
    }
}

/** Estado vacío con personalidad propia. */
@Composable
fun FunEmptyState(title: String, subtitle: String, modifier: Modifier = Modifier) {
    Column(
        modifier = modifier.padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(title, style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
        Text(subtitle, style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center)
    }
}

/** Fila de votos FUN VOTE R1: pulgares arriba/abajo con contadores. */
@Composable
fun VoteButtons(
    post: PostUi,
    onVote: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    // Animación al votar: pequeño "pop" cuando cambia el voto activo.
    val scale by animateFloatAsState(
        targetValue = if (post.myVote != 0) 1.08f else 1f,
        animationSpec = tween(140),
        label = "votePop",
    )

    Row(modifier = modifier, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        VoteBox(
            icon = { Icon(Icons.Filled.ThumbUp, contentDescription = "Votar positivo", tint = FunColors.Black) },
            count = post.upvotes,
            active = post.myVote == 1,
            scale = scale,
            onClick = { onVote(1) },
        )
        VoteBox(
            // material-icons-core no incluye ThumbDown: se rota ThumbUp 180°.
            icon = { Icon(Icons.Filled.ThumbUp, contentDescription = "Votar negativo", tint = FunColors.Black, modifier = Modifier.rotate(180f)) },
            count = post.downvotes,
            active = post.myVote == -1,
            scale = scale,
            onClick = { onVote(-1) },
        )
    }
}

@Composable
private fun VoteBox(
    icon: @Composable () -> Unit,
    count: Int,
    active: Boolean,
    scale: Float,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .funShadow(4.dp)
            .background(if (active) FunColors.Yellow else FunColors.White)
            .border(3.dp, FunColors.Black)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 10.dp, vertical = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Box(Modifier.width(24.dp * scale).widthIn(min = 20.dp), contentAlignment = Alignment.Center) { icon() }
            Text(
                text = count.toString(),
                style = MaterialTheme.typography.labelLarge,
            )
        }
    }
}
