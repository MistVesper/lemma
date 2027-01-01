package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme

/** A summary row per mounted parameter; tapping one calls [onOpen] with its key. */
@Composable
internal fun ParameterRows(
    parameters: List<ParameterEntry>,
    onOpen: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (parameters.isEmpty()) {
        Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
                text = stringResource(R.string.provider_empty_params),
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.textSecondary,
            )
        }
    } else {
        LazyColumn(modifier = modifier.fillMaxSize()) {
            items(parameters, key = { it.meta.key }) { entry ->
                ParameterRow(entry = entry, onClick = { onOpen(entry.meta.key) })
            }
        }
    }
}

@Composable
private fun ParameterRow(entry: ParameterEntry, onClick: () -> Unit) {
    val value = defaultWireValue(entry)
    Column(
        modifier =
            Modifier.fillMaxWidth()
                .heightIn(min = 72.dp)
                .clickable(role = Role.Button, onClick = onClick)
                .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterVertically),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FeatureHeading(meta = entry.meta, modifier = Modifier.weight(1f))
            Text(
                text = value ?: unsetSummary(entry),
                style =
                    if (value == null) LemmaTheme.typography.body
                    else LemmaTheme.typography.small.copy(fontFamily = LemmaMonoFontFamily),
                color =
                    if (value == null) LemmaTheme.colors.textSecondary else LemmaTheme.colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.widthIn(max = 128.dp),
            )
        }
        WirePath(path = entry.meta.wire)
    }
}

/** The default value the parameter of [entry] sends; null when it has none. */
private fun defaultWireValue(entry: ParameterEntry): String? =
    when (entry) {
        is ParameterEntry.Flag -> null
        is ParameterEntry.Param ->
            when (val domain = entry.spec?.domain) {
                is ParamDomain.Bool -> domain.defaultValue?.toString()
                is ParamDomain.Enum -> domain.defaultValue
                is ParamDomain.IntRange -> domain.defaultValue?.toString()
                is ParamDomain.FloatRange -> domain.defaultValue?.toString()
                is ParamDomain.StringList,
                null -> null
            }
    }

/** What stands in for a default value: a flag is on, a list has a length, the rest is not sent. */
@Composable
@ReadOnlyComposable
private fun unsetSummary(entry: ParameterEntry): String =
    when (entry) {
        is ParameterEntry.Flag -> stringResource(R.string.provider_status_enabled)
        is ParameterEntry.Param -> {
            val domain = entry.spec?.domain
            if (domain is ParamDomain.StringList) {
                "${stringResource(R.string.provider_max_sequences)} ${domain.maxItems}"
            } else {
                stringResource(R.string.provider_not_sent)
            }
        }
    }
