package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.BasicSecureTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme

/** A secret with a button that shows it; [onDone] is the Done action of the keyboard. */
@Composable
fun LemmaPasswordField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    enabled: Boolean = true,
    @DrawableRes leadingIcon: Int? = null,
    onDone: (() -> Unit)? = null,
) {
    val state = rememberSyncedTextFieldState(value = value, onValueChange = onValueChange)
    var visible by remember { mutableStateOf(false) }
    val interactionSource = remember { MutableInteractionSource() }
    val focusManager = LocalFocusManager.current
    LemmaFieldFrame(
        interactionSource = interactionSource,
        isEmpty = state.text.isEmpty(),
        placeholder = placeholder,
        enabled = enabled,
        isError = false,
        leadingIcon = leadingIcon,
        trailingContent = {
            LemmaIconButton(
                icon = if (visible) R.drawable.icon_eye_off else R.drawable.icon_eye,
                contentDescription =
                    stringResource(
                        if (visible) {
                            R.string.password_input_hide
                        } else {
                            R.string.password_input_show
                        }
                    ),
                onClick = { visible = !visible },
                tint = LemmaTheme.colors.textSecondary,
            )
        },
        modifier = modifier,
    ) {
        BasicSecureTextField(
            state = state,
            enabled = enabled,
            textObfuscationMode =
                if (visible) TextObfuscationMode.Visible else TextObfuscationMode.Hidden,
            keyboardOptions =
                KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password)
                    .withDone(onDone),
            onKeyboardAction = doneHandler(onDone, focusManager),
            textStyle = LemmaTheme.typography.body.copy(color = LemmaTheme.colors.text),
            cursorBrush = SolidColor(LemmaTheme.colors.text),
            interactionSource = interactionSource,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
