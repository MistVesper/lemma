package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.DISABLED_ALPHA
import io.github.mistvesper.lemma.theme.LemmaTheme

/** A labeled button, whose corners widen while it is pressed. */
@Composable
fun LemmaButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    variant: LemmaButtonVariant = LemmaButtonVariant.Primary,
    enabled: Boolean = true,
    @DrawableRes icon: Int? = null,
) {
    val interactionSource = remember { MutableInteractionSource() }
    val primary = variant == LemmaButtonVariant.Primary
    val fill = controlFill(interactionSource, rest = LemmaTheme.colors.fill)
    val containerColor = variant.background(LemmaTheme.colors, fill)
    val contentColor = variant.content(LemmaTheme.colors)

    Button(
        onClick = onClick,
        shapes =
            ButtonDefaults.shapes(
                shape = LemmaTheme.shapes.md,
                pressedShape = LemmaTheme.shapes.xl,
            ),
        modifier =
            modifier.heightIn(min = 48.dp).alpha(if (enabled || primary) 1f else DISABLED_ALPHA),
        enabled = enabled,
        colors =
            ButtonDefaults.buttonColors(
                containerColor = containerColor,
                contentColor = contentColor,
                disabledContainerColor = if (primary) LemmaTheme.colors.fill else containerColor,
                disabledContentColor =
                    if (primary) LemmaTheme.colors.textTertiary else contentColor,
            ),
        elevation = null,
        border = highContrastFocusBorder(interactionSource),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        interactionSource = interactionSource,
    ) {
        if (icon != null) {
            Icon(
                painter = painterResource(icon),
                contentDescription = null,
                modifier = Modifier.size(16.dp),
            )
            Spacer(modifier = Modifier.width(6.dp))
        }
        Text(
            text = text,
            style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
        )
    }
}
