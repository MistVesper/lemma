package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.DISABLED_ALPHA
import io.github.mistvesper.lemma.theme.LemmaTheme

private const val MAX_LINES = 6

/**
 * A box of [header] sections above a message field and a footer row of [footer] controls with a
 * round button, squarer while pressed, that shows [actionIcon] and calls [onAction] while
 * [actionEnabled]; [focusRequester] moves the keyboard focus into the field. Unless [enabled], the
 * field and the footer are dimmed, and the field and the round button take no input. An [overlay]
 * covers and dims them the same way and takes the place of the round button.
 */
@Composable
fun LemmaInput(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    @DrawableRes actionIcon: Int,
    actionDescription: String,
    actionEnabled: Boolean,
    onAction: () -> Unit,
    focusRequester: FocusRequester,
    overlay: (@Composable BoxScope.() -> Unit)?,
    header: @Composable ColumnScope.() -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    footer: @Composable RowScope.() -> Unit,
) {
    val isOpen = enabled && overlay == null
    val state = rememberSyncedTextFieldState(value = value, onValueChange = onValueChange)
    val interactionSource = remember { MutableInteractionSource() }
    val border =
        highContrastFocusBorder(interactionSource) ?: BorderStroke(1.dp, LemmaTheme.colors.border)
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .clip(LemmaTheme.shapes.xl)
                .background(LemmaTheme.colors.surface)
                .border(border, LemmaTheme.shapes.xl)
    ) {
        header()
        Box {
            Column(modifier = Modifier.alpha(if (isOpen) 1f else DISABLED_ALPHA)) {
                Box(
                    modifier =
                        Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp)
                ) {
                    if (state.text.isEmpty()) {
                        Text(
                            text = placeholder,
                            color = LemmaTheme.colors.textTertiary,
                            style = LemmaTheme.typography.reading,
                        )
                    }
                    BasicTextField(
                        state = state,
                        enabled = isOpen,
                        textStyle =
                            LemmaTheme.typography.reading.copy(color = LemmaTheme.colors.text),
                        cursorBrush = SolidColor(LemmaTheme.colors.text),
                        interactionSource = interactionSource,
                        lineLimits = TextFieldLineLimits.MultiLine(maxHeightInLines = MAX_LINES),
                        modifier = Modifier.fillMaxWidth().focusRequester(focusRequester),
                    )
                }
                Row(
                    modifier =
                        Modifier.fillMaxWidth().padding(start = 12.dp, end = 4.dp, bottom = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    footer()
                    ActionButton(
                        icon = actionIcon,
                        description = actionDescription,
                        enabled = isOpen && actionEnabled,
                        onClick = onAction,
                        modifier = Modifier.alpha(if (overlay == null) 1f else 0f),
                    )
                }
            }
            overlay?.invoke(this)
        }
    }
}

@Composable
private fun ActionButton(
    @DrawableRes icon: Int,
    description: String,
    enabled: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val haptics = LocalHapticFeedback.current
    IconButton(
        onClick = {
            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
            onClick()
        },
        modifier = modifier,
        shapes =
            IconButtonDefaults.shapes(shape = CircleShape, pressedShape = LemmaTheme.shapes.lg),
        enabled = enabled,
        colors =
            IconButtonDefaults.iconButtonColors(
                containerColor = LemmaTheme.colors.primary,
                contentColor = LemmaTheme.colors.onPrimary,
                disabledContainerColor = LemmaTheme.colors.fill,
                disabledContentColor = LemmaTheme.colors.textTertiary,
            ),
    ) {
        Icon(
            painter = painterResource(icon),
            contentDescription = description,
            modifier = Modifier.size(18.dp),
        )
    }
}
