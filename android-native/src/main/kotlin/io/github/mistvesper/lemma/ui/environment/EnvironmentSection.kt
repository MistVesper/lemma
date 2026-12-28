package io.github.mistvesper.lemma.ui.environment

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.ErrorLine
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSettingsGroup
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import io.github.mistvesper.lemma.ui.components.commitOnFocusLeave
import io.github.mistvesper.lemma.ui.components.settingsCard

/**
 * A list of the environment under [title] and [description]: its [rows], or [emptyNote] in their
 * place when set, above a button that adds one.
 */
@Composable
internal fun EnvironmentSection(
    title: String,
    description: String,
    emptyNote: String?,
    addLabel: String,
    onAdd: () -> Unit,
    modifier: Modifier = Modifier,
    rows: @Composable ColumnScope.() -> Unit,
) {
    LemmaSettingsGroup(label = title, modifier = modifier, description = description) {
        Column(
            modifier = Modifier.fillMaxWidth().settingsCard().padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            emptyNote?.let {
                Text(
                    text = it,
                    style = LemmaTheme.typography.body,
                    color = LemmaTheme.colors.textSecondary,
                )
            }
            rows()
            LemmaButton(
                text = addLabel,
                onClick = onAdd,
                modifier = Modifier.fillMaxWidth(),
                variant = LemmaButtonVariant.Secondary,
                icon = R.drawable.icon_plus,
            )
        }
    }
}

/**
 * One row of an [EnvironmentSection]: its [fields] beside a button that removes it. [onCommit] runs
 * once the focus leaves the row.
 */
@Composable
internal fun EnvironmentRow(
    removeLabel: String,
    onCommit: () -> Unit,
    onRemove: () -> Unit,
    modifier: Modifier = Modifier,
    fields: @Composable ColumnScope.() -> Unit,
) {
    Row(modifier = modifier.commitOnFocusLeave(onCommit)) {
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(6.dp),
            content = fields,
        )
        LemmaIconButton(
            icon = R.drawable.icon_x,
            contentDescription = removeLabel,
            onClick = onRemove,
            tint = LemmaTheme.colors.textSecondary,
        )
    }
}

/**
 * A field of an [EnvironmentRow] for text a shell reads literally, above its [error]; [onDone] is
 * the Done action of the keyboard.
 */
@Composable
internal fun EnvironmentField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    error: UiText?,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        LemmaTextField(
            value = value,
            onValueChange = onValueChange,
            placeholder = placeholder,
            isError = error != null,
            keyboardOptions =
                KeyboardOptions(
                    capitalization = KeyboardCapitalization.None,
                    autoCorrectEnabled = false,
                ),
            textStyle = LemmaTheme.typography.body.copy(fontFamily = LemmaMonoFontFamily),
            onDone = onDone,
        )
        ErrorLine(error)
    }
}
