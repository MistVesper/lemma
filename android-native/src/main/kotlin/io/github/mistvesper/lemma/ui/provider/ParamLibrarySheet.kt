package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import io.github.mistvesper.lemma.ui.components.ModelBrand

/**
 * The searchable library of the parameters a model of [brand] lacks, by vendor scope; it stays open
 * to add several. A search also finds mounted parameters, whose key [onOpen] receives.
 */
@Composable
internal fun ParamLibrarySheet(
    parameters: List<ParameterEntry>,
    brand: ModelBrand?,
    onAdd: (ParameterEntry) -> Unit,
    onOpen: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var query by remember { mutableStateOf("") }
    val labels = parameters.associate { it.meta.key to featureLabelText(it.meta.key) }
    val text = query.trim()
    val groups =
        parameters
            .filter { entry ->
                if (text.isEmpty()) !entry.mounted
                else entry.matches(text, labels.getValue(entry.meta.key))
            }
            .groupBy { parameterScope(it.meta.vendors, brand) }
            .toSortedMap()
    LemmaBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.provider_add_param),
    ) {
        LemmaTextField(
            value = query,
            onValueChange = { query = it },
            placeholder = stringResource(R.string.provider_param_search_placeholder),
            leadingIcon = R.drawable.icon_search,
        )
        Spacer(modifier = Modifier.height(8.dp))
        LazyColumn(modifier = Modifier.weight(1f, fill = false).fillMaxWidth()) {
            groups.forEach { (scope, entries) ->
                item(key = scope.name) {
                    Text(
                        text = scopeLabel(scope, brand),
                        style = LemmaTheme.typography.small.copy(fontWeight = FontWeight.Medium),
                        color = LemmaTheme.colors.textTertiary,
                        modifier =
                            Modifier.padding(top = 12.dp, bottom = 4.dp).semantics { heading() },
                    )
                }
                items(entries, key = { it.meta.key }) { entry ->
                    LibraryRow(
                        entry = entry,
                        onClick = { if (entry.mounted) onOpen(entry.meta.key) else onAdd(entry) },
                    )
                }
            }
            if (groups.isEmpty()) {
                item(key = "empty") {
                    Text(
                        text = stringResource(R.string.provider_no_params),
                        style = LemmaTheme.typography.body,
                        color = LemmaTheme.colors.textSecondary,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth().padding(vertical = 20.dp),
                    )
                }
            }
        }
        LemmaButton(
            text = stringResource(R.string.provider_param_done),
            onClick = onDismiss,
            modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
        )
    }
}

/** One parameter of the library, marked as enabled once the model has it. */
@Composable
private fun LibraryRow(entry: ParameterEntry, onClick: () -> Unit) {
    val addLabel = stringResource(R.string.provider_mount_feature, featureLabelText(entry.meta.key))
    Row(
        modifier =
            Modifier.fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(LemmaTheme.shapes.md)
                .clickable(
                    onClickLabel = addLabel.takeUnless { entry.mounted },
                    role = Role.Button,
                    onClick = onClick,
                )
                .padding(vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            FeatureHeading(meta = entry.meta)
            Text(
                text = featureDescriptionText(entry.meta.key),
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.textTertiary,
            )
            WirePath(path = entry.meta.wire)
        }
        if (entry.mounted) {
            Text(
                text = stringResource(R.string.provider_status_enabled),
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.textSecondary,
            )
        } else {
            Icon(
                painter = painterResource(R.drawable.icon_plus),
                contentDescription = null,
                tint = LemmaTheme.colors.text,
                modifier = Modifier.size(20.dp),
            )
        }
    }
}

@Composable
@ReadOnlyComposable
private fun scopeLabel(scope: ParameterScope, brand: ModelBrand?): String =
    stringResource(
        when (scope) {
            ParameterScope.ModelVendor ->
                brand?.let(::brandLabel) ?: R.string.provider_other_vendors
            ParameterScope.Standard -> R.string.provider_standard_group
            ParameterScope.Generic -> R.string.provider_vendor_generic
            ParameterScope.OtherVendors -> R.string.provider_other_vendors
            ParameterScope.Legacy -> R.string.provider_vendor_legacy
        }
    )

private fun ParameterEntry.matches(text: String, label: String): Boolean =
    (listOf(label, meta.key, meta.wire) + meta.vendors).any { it.contains(text, ignoreCase = true) }
