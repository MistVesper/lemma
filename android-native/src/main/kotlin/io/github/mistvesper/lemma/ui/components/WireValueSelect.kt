package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme

/**
 * A dropdown selector over [options] with an optional [unsetLabel] representing `null`, using a 48
 * dp borderless fill trigger and [LemmaDropdownMenu].
 */
@Composable
internal fun <T> WireValueSelect(
    label: String,
    value: T?,
    options: List<WireSelectOption<T>>,
    unsetLabel: String?,
    onValueChange: (T?) -> Unit,
    modifier: Modifier = Modifier,
) {
    var expanded by remember { mutableStateOf(false) }
    val selectedLabel =
        options.firstOrNull { it.value == value }?.label
            ?: AnnotatedString(unsetLabel ?: value?.toString().orEmpty())

    Box(modifier = modifier) {
        LemmaSelectTrigger(
            label = label,
            selected = selectedLabel,
            onClick = { expanded = true },
            color =
                if (value == null && unsetLabel != null) LemmaTheme.colors.textSecondary
                else LemmaTheme.colors.text,
        )
        LemmaDropdownMenu(expanded = expanded, onDismiss = { expanded = false }) {
            unsetLabel?.let { unset ->
                LemmaDropdownMenuItem(
                    title = unset,
                    icon = if (value == null) R.drawable.icon_check else null,
                    onClick = {
                        expanded = false
                        onValueChange(null)
                    },
                )
            }
            options.forEach { option ->
                LemmaDropdownMenuItem(
                    title = option.label,
                    icon = if (option.value == value) R.drawable.icon_check else null,
                    onClick = {
                        expanded = false
                        onValueChange(option.value)
                    },
                )
            }
        }
    }
}
