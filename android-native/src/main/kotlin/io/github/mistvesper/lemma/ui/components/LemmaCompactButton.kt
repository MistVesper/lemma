package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme

/** A secondary button 36 dp high inside a 48 dp touch target, for a title row. */
@Composable
internal fun LemmaCompactButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val interactionSource = remember { MutableInteractionSource() }
    Button(
        onClick = onClick,
        shapes =
            ButtonDefaults.shapes(
                shape = LemmaTheme.shapes.md,
                pressedShape = LemmaTheme.shapes.xl,
            ),
        modifier = modifier.minimumInteractiveComponentSize().heightIn(min = 36.dp, max = 36.dp),
        colors =
            ButtonDefaults.buttonColors(
                containerColor = controlFill(interactionSource, rest = LemmaTheme.colors.fill),
                contentColor = LemmaTheme.colors.text,
            ),
        elevation = null,
        border = highContrastFocusBorder(interactionSource),
        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
        interactionSource = interactionSource,
    ) {
        Text(
            text = text,
            style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
        )
    }
}
