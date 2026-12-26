package io.github.mistvesper.lemma.ui.components

import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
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
    val haptics = LocalHapticFeedback.current
    Switch(
        checked = checked,
        onCheckedChange =
            onCheckedChange?.let { change ->
                { value ->
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    change(value)
                }
            },
        modifier = modifier.alpha(if (enabled) 1f else DISABLED_ALPHA),
        enabled = enabled,
        colors =
            SwitchDefaults.colors(
                checkedThumbColor = LemmaTheme.colors.onPrimary,
                checkedTrackColor = LemmaTheme.colors.primary,
                uncheckedThumbColor = LemmaTheme.colors.textTertiary,
                uncheckedTrackColor = LemmaTheme.colors.fill,
                uncheckedBorderColor = LemmaTheme.colors.outline,
                disabledCheckedThumbColor = LemmaTheme.colors.onPrimary,
                disabledCheckedTrackColor = LemmaTheme.colors.primary,
                disabledUncheckedThumbColor = LemmaTheme.colors.textTertiary,
                disabledUncheckedTrackColor = LemmaTheme.colors.fill,
                disabledUncheckedBorderColor = LemmaTheme.colors.outline,
            ),
    )
}
