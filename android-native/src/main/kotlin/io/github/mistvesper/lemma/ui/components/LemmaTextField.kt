package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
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
import androidx.compose.foundation.text.input.KeyboardActionHandler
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
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.DISABLED_ALPHA
import io.github.mistvesper.lemma.theme.LemmaTheme

/**
 * An input for a `canvas` or `surface` container, outlined in the `danger` color when [isError];
 * [focusRequester] moves the keyboard focus into it, and [trailingContent] takes the place of the
 * end and vertical padding. With [onDone] the keyboard offers its Done action, which clears focus,
 * calls it, and hides the keyboard.
 */
@Composable
fun LemmaTextField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    enabled: Boolean = true,
    singleLine: Boolean = true,
    isError: Boolean = false,
    @DrawableRes leadingIcon: Int? = null,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    textStyle: TextStyle = LemmaTheme.typography.body,
    focusRequester: FocusRequester? = null,
    onDone: (() -> Unit)? = null,
    trailingContent: (@Composable () -> Unit)? = null,
) {
    val state = rememberSyncedTextFieldState(value = value, onValueChange = onValueChange)
    val interactionSource = remember { MutableInteractionSource() }
    val focusManager = LocalFocusManager.current
    LemmaFieldFrame(
        interactionSource = interactionSource,
        isEmpty = state.text.isEmpty(),
        placeholder = placeholder,
        enabled = enabled,
        isError = isError,
        leadingIcon = leadingIcon,
        trailingContent = trailingContent,
        modifier = modifier,
    ) {
        BasicTextField(
            state = state,
            enabled = enabled,
            lineLimits =
                if (singleLine) TextFieldLineLimits.SingleLine else TextFieldLineLimits.Default,
            keyboardOptions = keyboardOptions.withDone(onDone),
            onKeyboardAction = doneHandler(onDone, focusManager),
            textStyle = textStyle.copy(color = LemmaTheme.colors.text),
            cursorBrush = SolidColor(LemmaTheme.colors.text),
            interactionSource = interactionSource,
            modifier =
                Modifier.fillMaxWidth()
                    .then(focusRequester?.let { Modifier.focusRequester(it) } ?: Modifier),
        )
    }
}

/** These options with the Done action when [onDone] handles it. */
internal fun KeyboardOptions.withDone(onDone: (() -> Unit)?): KeyboardOptions =
    if (onDone == null) this else copy(imeAction = ImeAction.Done)

/**
 * Clears focus, calls [onDone], and hides the keyboard; null leaves the keyboard its own action.
 */
internal fun doneHandler(
    onDone: (() -> Unit)?,
    focusManager: FocusManager,
): KeyboardActionHandler? = onDone?.let { done ->
    KeyboardActionHandler { hideKeyboard ->
        clearFocusWithoutCommit(focusManager)
        done()
        hideKeyboard()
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

/**
 * The box of a field, which shows [placeholder] while [isEmpty] and reports to [interactionSource].
 */
@Composable
internal fun LemmaFieldFrame(
    interactionSource: InteractionSource,
    isEmpty: Boolean,
    placeholder: String,
    enabled: Boolean,
    isError: Boolean,
    @DrawableRes leadingIcon: Int?,
    trailingContent: (@Composable () -> Unit)?,
    modifier: Modifier = Modifier,
    field: @Composable () -> Unit,
) {
    val focused by interactionSource.collectIsFocusedAsState()
    val shape = LemmaTheme.shapes.lg
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .alpha(if (enabled) 1f else DISABLED_ALPHA)
                .controlSurface(interactionSource, shape)
                .then(
                    if (isError) Modifier.border(1.dp, LemmaTheme.colors.danger, shape)
                    else Modifier
                )
                .padding(start = 16.dp, end = if (trailingContent == null) 16.dp else 4.dp)
                .padding(vertical = if (trailingContent == null) 14.dp else 0.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leadingIcon != null) {
            Icon(
                painter = painterResource(leadingIcon),
                contentDescription = null,
                tint = LemmaTheme.colors.textTertiary,
                modifier = Modifier.size(18.dp),
            )
            Spacer(modifier = Modifier.width(10.dp))
        }
        Box(modifier = Modifier.weight(1f)) {
            if (isEmpty) {
                Text(
                    text = placeholder,
                    color =
                        if (focused) LemmaTheme.colors.textSecondary
                        else LemmaTheme.colors.textTertiary,
                    style = LemmaTheme.typography.body,
                    maxLines = 1,
                )
            }
            field()
        }
        trailingContent?.invoke()
    }
}
