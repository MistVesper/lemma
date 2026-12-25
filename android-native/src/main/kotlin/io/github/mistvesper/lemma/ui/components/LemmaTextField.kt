package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.DISABLED_ALPHA
import io.github.mistvesper.lemma.theme.LemmaTheme

/**
 * An input on the elevated surface; [focusRequester] moves the keyboard focus into it, and
 * [trailingContent] takes the place of the end and vertical padding.
 */
@Composable
fun LemmaTextField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    enabled: Boolean = true,
    singleLine: Boolean = true,
    @DrawableRes leadingIcon: Int? = null,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    textStyle: TextStyle = LemmaTheme.typography.body,
    focusRequester: FocusRequester? = null,
    trailingContent: (@Composable () -> Unit)? = null,
) {
    val state = rememberSyncedTextFieldState(value = value, onValueChange = onValueChange)
    LemmaFieldFrame(
        isEmpty = state.text.isEmpty(),
        placeholder = placeholder,
        enabled = enabled,
        leadingIcon = leadingIcon,
        trailingContent = trailingContent,
        modifier = modifier,
    ) {
        BasicTextField(
            state = state,
            enabled = enabled,
            lineLimits =
                if (singleLine) TextFieldLineLimits.SingleLine else TextFieldLineLimits.Default,
            keyboardOptions = keyboardOptions,
            textStyle = textStyle.copy(color = LemmaTheme.colors.foreground),
            cursorBrush = SolidColor(LemmaTheme.colors.brand),
            modifier =
                Modifier.fillMaxWidth()
                    .then(focusRequester?.let { Modifier.focusRequester(it) } ?: Modifier),
        )
    }
}

@Composable
internal fun rememberSyncedTextFieldState(
    value: String,
    onValueChange: (String) -> Unit,
): TextFieldState {
    val state = remember { TextFieldState(value) }
    var lastValue by remember { mutableStateOf(value) }
    val currentOnValueChange by rememberUpdatedState(onValueChange)
    if (value != lastValue) {
        lastValue = value
        state.setTextAndPlaceCursorAtEnd(value)
    }
    LaunchedEffect(state) {
        snapshotFlow { state.text.toString() }
            .collect { text ->
                if (text != lastValue) {
                    lastValue = text
                    currentOnValueChange(text)
                }
            }
    }
    return state
}

@Composable
internal fun LemmaFieldFrame(
    isEmpty: Boolean,
    placeholder: String,
    enabled: Boolean,
    @DrawableRes leadingIcon: Int?,
    trailingContent: (@Composable () -> Unit)?,
    modifier: Modifier = Modifier,
    field: @Composable () -> Unit,
) {
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = 52.dp)
                .alpha(if (enabled) 1f else DISABLED_ALPHA)
                .clip(LemmaTheme.shapes.md)
                .background(LemmaTheme.colors.surface)
                .border(1.dp, LemmaTheme.colors.input, LemmaTheme.shapes.md)
                .padding(start = 16.dp, end = if (trailingContent == null) 16.dp else 4.dp)
                .padding(vertical = if (trailingContent == null) 14.dp else 0.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leadingIcon != null) {
            Icon(
                painter = painterResource(leadingIcon),
                contentDescription = null,
                tint = LemmaTheme.colors.subtleForeground,
                modifier = Modifier.size(18.dp),
            )
            Spacer(modifier = Modifier.width(10.dp))
        }
        Box(modifier = Modifier.weight(1f)) {
            if (isEmpty) {
                Text(
                    text = placeholder,
                    color = LemmaTheme.colors.subtleForeground,
                    style = LemmaTheme.typography.body,
                    maxLines = 1,
                )
            }
            field()
        }
        trailingContent?.invoke()
    }
}
