package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.surface.ResolvedVendor
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant

/**
 * What the mounted parameter of [entry] does and the default value it sends, with the options or
 * bounds the model accepts. Picking an option also dismisses the sheet.
 */
@Composable
internal fun ParamDetailSheet(
    entry: ParameterEntry,
    currentVendor: ResolvedVendor?,
    onChange: (ParamSpec) -> Unit,
    onRemove: () -> Unit,
    onDismiss: () -> Unit,
) {
    LemmaBottomSheet(onDismiss = onDismiss) {
        Column(
            modifier =
                Modifier.weight(1f, fill = false)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            FeatureHeading(
                meta = entry.meta,
                currentVendor = currentVendor,
                modifier = Modifier.semantics { heading() },
                style = LemmaTheme.typography.title,
            )
            Text(
                text = featureDescriptionText(entry.meta.key),
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.textSecondary,
            )
            WirePath(path = entry.meta.wire)
            when (entry) {
                is ParameterEntry.Flag -> Unit
                is ParameterEntry.Param ->
                    entry.spec?.let { spec ->
                        ParamDomainFields(
                            spec = spec,
                            catalog = entry.catalog,
                            onChange = onChange,
                            onPick = { picked ->
                                onChange(picked)
                                onDismiss()
                            },
                            modifier = Modifier.padding(top = 8.dp),
                        )
                    }
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            LemmaButton(
                text = stringResource(R.string.provider_remove_param),
                onClick = onRemove,
                modifier = Modifier.weight(1f),
                variant = LemmaButtonVariant.Secondary,
            )
            LemmaButton(
                text = stringResource(R.string.provider_param_done),
                onClick = onDismiss,
                modifier = Modifier.weight(1f),
            )
        }
    }
}

/** The editor of the domain of [spec]; [onPick] receives a chosen option, [onChange] the rest. */
@Composable
private fun ParamDomainFields(
    spec: ParamSpec,
    catalog: ParamCatalogItem,
    onChange: (ParamSpec) -> Unit,
    onPick: (ParamSpec) -> Unit,
    modifier: Modifier = Modifier,
) {
    val key = spec.key
    val template = catalog.template.domain
    when (val domain = spec.domain) {
        is ParamDomain.Bool ->
            BoolOptions(
                paramKey = key,
                value = domain.defaultValue,
                onPick = { onPick(ParamSpec(key, ParamDomain.Bool(it))) },
                modifier = modifier,
            )
        is ParamDomain.Enum ->
            EnumOptions(
                paramKey = key,
                choices = (template as? ParamDomain.Enum)?.values ?: domain.values,
                domain = domain,
                onPick = { onPick(ParamSpec(key, domain.copy(defaultValue = it))) },
                onAllowedChange = { allowed ->
                    val kept = domain.defaultValue?.takeIf { it in allowed }
                    onChange(ParamSpec(key, ParamDomain.Enum(allowed, kept)))
                },
                modifier = modifier,
            )
        is ParamDomain.IntRange ->
            IntRangeDomainFields(
                key = key,
                domain = domain,
                template = template as? ParamDomain.IntRange,
                onChange = onChange,
                modifier = modifier,
            )
        is ParamDomain.FloatRange ->
            FloatRangeDomainFields(
                key = key,
                domain = domain,
                template = template as? ParamDomain.FloatRange,
                onChange = onChange,
                modifier = modifier,
            )
        is ParamDomain.StringList ->
            StringListDomainFields(
                key = key,
                domain = domain,
                onChange = onChange,
                modifier = modifier,
            )
    }
}
