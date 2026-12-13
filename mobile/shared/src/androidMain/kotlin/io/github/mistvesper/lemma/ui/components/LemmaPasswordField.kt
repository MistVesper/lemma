package io.github.mistvesper.lemma.ui.components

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
import androidx.compose.ui.text.input.KeyboardType
import io.github.mistvesper.lemma.theme.LemmaTheme
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.icon_eye
import lemma.mobile.shared.generated.resources.icon_eye_off
import lemma.mobile.shared.generated.resources.password_input_hide
import lemma.mobile.shared.generated.resources.password_input_show
import org.jetbrains.compose.resources.DrawableResource
import org.jetbrains.compose.resources.stringResource

@Composable
fun LemmaPasswordField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    enabled: Boolean = true,
    leadingIcon: DrawableResource? = null,
) {
    val state = rememberSyncedTextFieldState(value = value, onValueChange = onValueChange)
    var visible by remember { mutableStateOf(false) }
    LemmaFieldFrame(
        isEmpty = state.text.isEmpty(),
        placeholder = placeholder,
        enabled = enabled,
        leadingIcon = leadingIcon,
        trailingContent = {
            LemmaIconButton(
                icon = if (visible) Res.drawable.icon_eye_off else Res.drawable.icon_eye,
                contentDescription =
                    stringResource(
                        if (visible) {
                            Res.string.password_input_hide
                        } else {
                            Res.string.password_input_show
                        }
                    ),
                onClick = { visible = !visible },
                tint = LemmaTheme.colors.mutedForeground,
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
                KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password),
            textStyle = LemmaTheme.typography.body.copy(color = LemmaTheme.colors.foreground),
            cursorBrush = SolidColor(LemmaTheme.colors.brand),
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
