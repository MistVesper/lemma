package io.github.mistvesper.lemma.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import io.github.mistvesper.lemma.theme.LemmaTheme

/**
 * The borderless box of a control on a `canvas` or `surface` container, filled for the state that
 * [interactionSource] reports and outlined while focused in a high-contrast mode.
 */
@Composable
internal fun Modifier.controlSurface(
    interactionSource: InteractionSource,
    shape: Shape,
): Modifier {
    val outline = highContrastFocusBorder(interactionSource)
    return clip(shape)
        .background(controlFill(interactionSource, rest = LemmaTheme.colors.fill))
        .then(if (outline == null) Modifier else Modifier.border(outline, shape))
}

/**
 * The animated fill of a control: [rest], then `hover` while hovered or focused, then `selected`
 * while pressed, as [interactionSource] reports.
 */
@Composable
internal fun controlFill(interactionSource: InteractionSource, rest: Color): Color {
    val pressed by interactionSource.collectIsPressedAsState()
    val hovered by interactionSource.collectIsHoveredAsState()
    val focused by interactionSource.collectIsFocusedAsState()
    val target =
        when {
            pressed -> LemmaTheme.colors.selected
            hovered || focused -> LemmaTheme.colors.hover
            else -> rest
        }
    val fill by animateColorAsState(target, MaterialTheme.motionScheme.fastEffectsSpec())
    return fill
}
