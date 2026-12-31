package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.controlFill
import io.github.mistvesper.lemma.ui.components.highContrastFocusBorder

/**
 * A compact text button inside a composer section. A [primary] one is filled one step above other
 * controls, because `fill` nearly equals the `surface-low` of the section, and its corners widen
 * while it is pressed. A [text] wider than the button ends in an ellipsis.
 */
@Composable
internal fun ComposerAction(
    text: String,
    primary: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val interactionSource = remember { MutableInteractionSource() }
    val shapes = LemmaTheme.shapes
    Button(
        onClick = onClick,
        shapes =
            ButtonDefaults.shapes(
                shape = shapes.sm,
                pressedShape = if (primary) shapes.lg else shapes.sm,
            ),
        modifier = modifier.defaultMinSize(minWidth = 1.dp, minHeight = 1.dp),
        colors =
            ButtonDefaults.buttonColors(
                containerColor =
                    if (primary) controlFill(interactionSource, rest = LemmaTheme.colors.hover)
                    else Color.Transparent,
                contentColor = LemmaTheme.colors.text,
            ),
        elevation = null,
        border = highContrastFocusBorder(interactionSource),
        contentPadding = PaddingValues(horizontal = 4.dp, vertical = 4.dp),
        interactionSource = interactionSource,
    ) {
        Text(
            text = text,
            style =
                if (primary) {
                    LemmaTheme.typography.small.copy(fontWeight = FontWeight.Medium)
                } else {
                    LemmaTheme.typography.small
                },
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
