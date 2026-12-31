package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaTextField

/**
 * Stop sequences as removable mono chips above an input that appends distinct non-empty strings up
 * to [max].
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun StopSequencesField(
    label: String,
    value: List<String>,
    max: Int,
    onChange: (List<String>) -> Unit,
    modifier: Modifier = Modifier,
) {
    var draft by remember { mutableStateOf("") }
    val full = value.size >= max
    val addDraft = {
        if (!full && draft.isNotEmpty() && draft !in value) {
            onChange(value + draft)
        }
        draft = ""
    }

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (value.isNotEmpty()) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                value.forEach { stop ->
                    Row(
                        modifier =
                            Modifier.clip(LemmaTheme.shapes.md)
                                .background(LemmaTheme.colors.fill)
                                .padding(start = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = stop,
                            style =
                                LemmaTheme.typography.small.copy(fontFamily = LemmaMonoFontFamily),
                            color = LemmaTheme.colors.text,
                        )
                        LemmaIconButton(
                            icon = R.drawable.icon_x,
                            contentDescription = stringResource(R.string.session_remove_stop, stop),
                            onClick = { onChange(value.filterNot { it == stop }) },
                            tint = LemmaTheme.colors.textSecondary,
                        )
                    }
                }
            }
        }
        LemmaTextField(
            value = draft,
            onValueChange = { draft = it },
            enabled = !full,
            placeholder =
                if (full) pluralStringResource(R.plurals.session_stops_full, max, max)
                else stringResource(R.string.session_stop_placeholder),
            onDone = addDraft,
            modifier = Modifier.semantics { contentDescription = label },
        )
    }
}
