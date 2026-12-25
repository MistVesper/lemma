package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.DISABLED_ALPHA
import io.github.mistvesper.lemma.theme.LemmaTheme

/** A switch; a null [onCheckedChange] leaves the toggling to an enclosing toggleable row. */
@Composable
fun LemmaSwitch(
    checked: Boolean,
    onCheckedChange: ((Boolean) -> Unit)?,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    Switch(
        checked = checked,
        onCheckedChange = onCheckedChange,
        modifier = modifier.alpha(if (enabled) 1f else DISABLED_ALPHA),
        thumbContent =
            if (checked) {
                null
            } else {
                {
                    Box(Modifier.fillMaxSize().border(1.dp, LemmaTheme.colors.outline, CircleShape))
                }
            },
        enabled = enabled,
        colors =
            SwitchDefaults.colors(
                checkedThumbColor = LemmaTheme.colors.onPrimary,
                checkedTrackColor = LemmaTheme.colors.primary,
                uncheckedThumbColor = LemmaTheme.colors.surface,
                uncheckedTrackColor = LemmaTheme.colors.fill,
                uncheckedBorderColor = LemmaTheme.colors.outline,
                disabledCheckedThumbColor = LemmaTheme.colors.onPrimary,
                disabledCheckedTrackColor = LemmaTheme.colors.primary,
                disabledUncheckedThumbColor = LemmaTheme.colors.surface,
                disabledUncheckedTrackColor = LemmaTheme.colors.fill,
                disabledUncheckedBorderColor = LemmaTheme.colors.outline,
            ),
    )
}
