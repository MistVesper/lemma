package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CapabilityCatalogItem
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaSwitch
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.label
import io.github.mistvesper.lemma.ui.components.settingsCard

/**
 * Full-screen editor for one [model] under [apiFormat]: identity fields, basic capability switches,
 * and optional web capability flags and request parameters.
 */
@Composable
internal fun ModelEditScreen(
    model: Model,
    apiFormat: ApiFormat,
    capabilityCatalog: List<CapabilityCatalogItem>,
    paramCatalog: List<ParamCatalogItem>,
    onSave: (Model) -> Unit,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var draft by remember(model.id) { mutableStateOf(model) }
    val capabilities =
        remember(draft, apiFormat, capabilityCatalog) {
            basicCapabilityEntries(draft, apiFormat, capabilityCatalog)
        }
    val extended =
        remember(draft, apiFormat, capabilityCatalog, paramCatalog) {
            extendedFeatureEntries(draft, apiFormat, capabilityCatalog, paramCatalog)
        }
    val unmounted =
        remember(extended) {
            extended.filter { entry ->
                when (entry) {
                    is ExtendedFeatureEntry.WebCapability -> !entry.mounted
                    is ExtendedFeatureEntry.Param -> entry.spec == null
                }
            }
        }

    Column(
        modifier =
            modifier
                .fillMaxSize()
                .background(LemmaTheme.colors.canvas)
                .safeDrawingPadding()
                .imePadding()
    ) {
        LemmaTopBar(
            title = stringResource(R.string.provider_edit_model),
            subtitle = apiFormat.label(),
            onBack = onCancel,
            actions = {
                LemmaButton(
                    text = stringResource(R.string.common_cancel),
                    onClick = onCancel,
                    variant = LemmaButtonVariant.Secondary,
                )
                Spacer(modifier = Modifier.width(4.dp))
                LemmaButton(
                    text = stringResource(R.string.common_save),
                    onClick = {
                        val trimmed = draft.name.trim()
                        onSave(draft.copy(name = trimmed.ifEmpty { draft.id }))
                    },
                    variant = LemmaButtonVariant.Primary,
                )
            },
        )
        Column(
            modifier =
                Modifier.weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            ModelBasicFields(model = draft, onChange = { draft = it })
            if (capabilities.isNotEmpty()) {
                BasicFeaturesSection(
                    capabilities = capabilities,
                    onToggle = { key, enabled ->
                        draft = modelWithCapability(draft, apiFormat, key, enabled)
                    },
                )
            }
            if (extended.isNotEmpty()) {
                ExtendedFeaturesSection(
                    extended = extended,
                    unmounted = unmounted,
                    onMount = { entry ->
                        draft =
                            when (entry) {
                                is ExtendedFeatureEntry.WebCapability ->
                                    modelWithCapability(draft, apiFormat, entry.meta.key, true)
                                is ExtendedFeatureEntry.Param ->
                                    modelWithParam(
                                        draft,
                                        apiFormat,
                                        entry.meta.key,
                                        entry.catalog.template,
                                    )
                            }
                    },
                    onChangeParam = { key, next ->
                        draft = modelWithParam(draft, apiFormat, key, next)
                    },
                    onUnmount = { entry ->
                        draft =
                            when (entry) {
                                is ExtendedFeatureEntry.WebCapability ->
                                    modelWithCapability(draft, apiFormat, entry.meta.key, false)
                                is ExtendedFeatureEntry.Param ->
                                    modelWithParam(draft, apiFormat, entry.meta.key, null)
                            }
                    },
                )
            }
            Spacer(modifier = Modifier.height(16.dp))
        }
    }
}

@Composable
private fun BasicFeaturesSection(
    capabilities: List<BasicCapabilityEntry>,
    onToggle: (String, Boolean) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(
            text = stringResource(R.string.provider_basic_features),
            style = LemmaTheme.typography.title.copy(fontWeight = FontWeight.SemiBold),
            color = LemmaTheme.colors.text,
        )
        Column(modifier = Modifier.fillMaxWidth().settingsCard()) {
            capabilities.forEachIndexed { index, entry ->
                if (index > 0) {
                    HorizontalDivider(
                        color = LemmaTheme.colors.border,
                        modifier = Modifier.padding(start = 16.dp),
                    )
                }
                val switchLabel = featureLabelText(entry.meta.key)
                Row(
                    modifier =
                        Modifier.fillMaxWidth()
                            .heightIn(min = 56.dp)
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    FeatureSummary(meta = entry.meta, modifier = Modifier.weight(1f))
                    LemmaSwitch(
                        checked = entry.enabled,
                        onCheckedChange = { onToggle(entry.meta.key, it) },
                        modifier = Modifier.semantics { contentDescription = switchLabel },
                    )
                }
            }
        }
    }
}

@Composable
private fun ExtendedFeaturesSection(
    extended: List<ExtendedFeatureEntry>,
    unmounted: List<ExtendedFeatureEntry>,
    onMount: (ExtendedFeatureEntry) -> Unit,
    onChangeParam: (String, io.github.mistvesper.lemma.core.ParamSpec) -> Unit,
    onUnmount: (ExtendedFeatureEntry) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(
            text = stringResource(R.string.provider_extended_features),
            style = LemmaTheme.typography.title.copy(fontWeight = FontWeight.SemiBold),
            color = LemmaTheme.colors.text,
        )
        FeaturePool(entries = unmounted, onMount = onMount)
        extended.forEach { entry ->
            when (entry) {
                is ExtendedFeatureEntry.WebCapability ->
                    if (entry.mounted) {
                        ModelFeatureCard(
                            meta = entry.meta,
                            param = null,
                            onChangeParam = null,
                            onUnmount = { onUnmount(entry) },
                        )
                    }
                is ExtendedFeatureEntry.Param ->
                    entry.spec?.let { spec ->
                        ModelFeatureCard(
                            meta = entry.meta,
                            param = spec to entry.catalog,
                            onChangeParam = { next -> onChangeParam(entry.meta.key, next) },
                            onUnmount = { onUnmount(entry) },
                        )
                    }
            }
        }
    }
}
