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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ExtensionScope
import io.github.mistvesper.lemma.surface.ResolvedVendor
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaCompactButton
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaTextField

/** Key and test tag of the line between the two zones. */
internal const val ZONE_DIVIDER = "zone-divider"

/**
 * The searchable library of the parameters a model of [currentVendor] lacks, with those that suit
 * the model above a line and the rest below; it stays open to add several. A search also finds
 * mounted parameters, whose key [onOpen] receives.
 */
@Composable
internal fun ParamLibrarySheet(
    parameters: List<ParameterEntry>,
    currentVendor: ResolvedVendor?,
    onAdd: (ParameterEntry) -> Unit,
    onOpen: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var query by remember { mutableStateOf("") }
    val searchTexts = parameters.associate { it.meta.key to searchTexts(it.meta) }
    val text = query.trim()
    val listState = rememberLazyListState()
    LaunchedEffect(text) { listState.scrollToItem(0) }
    val zones =
        libraryZones(
            parameters.filter { entry ->
                if (text.isEmpty()) !entry.mounted
                else searchTexts.getValue(entry.meta.key).any { it.contains(text, true) }
            },
            currentVendor,
        )
    LemmaBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.provider_add_param),
        titleAction = {
            LemmaCompactButton(
                text = stringResource(R.string.provider_param_done),
                onClick = onDismiss,
            )
        },
    ) {
        LemmaTextField(
            value = query,
            onValueChange = { query = it },
            placeholder = stringResource(R.string.provider_param_search_placeholder),
            leadingIcon = R.drawable.icon_search,
            trailingContent =
                if (query.isEmpty()) {
                    null
                } else {
                    {
                        LemmaIconButton(
                            icon = R.drawable.icon_x,
                            contentDescription = stringResource(R.string.provider_clear_search),
                            onClick = { query = "" },
                            tint = LemmaTheme.colors.textSecondary,
                        )
                    }
                },
        )
        Spacer(modifier = Modifier.height(8.dp))
        LazyColumn(
            modifier = Modifier.weight(1f, fill = false).fillMaxWidth(),
            state = listState,
        ) {
            zones.forEachIndexed { index, zone ->
                if (index > 0 && text.isEmpty()) {
                    item(key = ZONE_DIVIDER) {
                        HorizontalDivider(
                            thickness = 1.dp,
                            color = LemmaTheme.colors.border,
                            modifier = Modifier.padding(vertical = 4.dp).testTag(ZONE_DIVIDER),
                        )
                    }
                }
                items(zone, key = { it.meta.key }) { entry ->
                    LibraryRow(
                        entry = entry,
                        currentVendor = currentVendor,
                        onClick = { if (entry.mounted) onOpen(entry.meta.key) else onAdd(entry) },
                    )
                }
            }
            if (zones.isEmpty()) {
                item(key = "empty") {
                    Text(
                        text =
                            stringResource(
                                if (text.isEmpty()) R.string.provider_all_params_enabled
                                else R.string.provider_no_matching_params
                            ),
                        style = LemmaTheme.typography.body,
                        color = LemmaTheme.colors.textSecondary,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth().padding(vertical = 20.dp),
                    )
                }
            }
        }
    }
}

/** One parameter of the library, marked as enabled once the model has it. */
@Composable
private fun LibraryRow(
    entry: ParameterEntry,
    currentVendor: ResolvedVendor?,
    onClick: () -> Unit,
) {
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
            FeatureHeading(meta = entry.meta, currentVendor = currentVendor)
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

/** What a search matches in the parameter of [meta]: its names and those of its scope. */
@Composable
@ReadOnlyComposable
private fun searchTexts(meta: FeatureMeta): List<String> =
    listOf(featureLabelText(meta.key), meta.key, meta.wire) +
        when (val scope = meta.scope) {
            ExtensionScope.Standard -> emptyList()
            ExtensionScope.Generic ->
                listOf("generic", stringResource(R.string.provider_vendor_generic))
            ExtensionScope.Legacy ->
                listOf("legacy", stringResource(R.string.provider_vendor_legacy))
            is ExtensionScope.Vendors ->
                scope.v1.flatMap { listOf(it.slug, stringResource(it.labelRes)) }
        }
