package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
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
    val interactionSource = remember { MutableInteractionSource() }
    val selectedLabel =
        options.firstOrNull { it.value == value }?.label
            ?: unsetLabel
            ?: value?.toString().orEmpty()

    Box(modifier = modifier) {
        Row(
            modifier =
                Modifier.fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .controlSurface(interactionSource, LemmaTheme.shapes.lg)
                    .clickable(
                        interactionSource = interactionSource,
                        indication = LocalIndication.current,
                        role = Role.DropdownList,
                        onClick = { expanded = true },
                    )
                    .semantics { contentDescription = "$label: $selectedLabel" }
                    .padding(horizontal = 14.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = selectedLabel,
                style = LemmaTheme.typography.body,
                color =
                    if (value == null && unsetLabel != null) LemmaTheme.colors.textSecondary
                    else LemmaTheme.colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Icon(
                painter = painterResource(R.drawable.icon_chevron_down),
                contentDescription = null,
                tint = LemmaTheme.colors.textSecondary,
                modifier = Modifier.size(16.dp),
            )
        }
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
