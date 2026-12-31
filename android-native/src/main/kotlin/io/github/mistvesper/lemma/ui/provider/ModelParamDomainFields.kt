package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.WireSelectOption
import io.github.mistvesper.lemma.ui.components.WireValueSelect

private val BOOL_OPTIONS =
    listOf(
        WireSelectOption(true, "true"),
        WireSelectOption(false, "false"),
    )

/** Domain-specific editors for a mounted [ParamSpec] in the model editor. */
@Composable
internal fun ModelParamDomainFields(
    spec: ParamSpec,
    catalog: ParamCatalogItem,
    onChange: (ParamSpec) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        when (val domain = spec.domain) {
            is ParamDomain.Bool ->
                BoolDomainFields(key = spec.key, domain = domain, onChange = onChange)
            is ParamDomain.Enum -> {
                val templateValues =
                    (catalog.template.domain as? ParamDomain.Enum)?.values.orEmpty()
                EnumDomainFields(
                    key = spec.key,
                    catalogValues = templateValues,
                    domain = domain,
                    onChange = onChange,
                )
            }
            is ParamDomain.IntRange ->
                IntRangeDomainFields(
                    key = spec.key,
                    domain = domain,
                    template = catalog.template.domain as? ParamDomain.IntRange,
                    onChange = onChange,
                )
            is ParamDomain.FloatRange ->
                FloatRangeDomainFields(
                    key = spec.key,
                    domain = domain,
                    template = catalog.template.domain as? ParamDomain.FloatRange,
                    onChange = onChange,
                )
            is ParamDomain.StringList ->
                StringListDomainFields(key = spec.key, domain = domain, onChange = onChange)
        }
    }
}

@Composable
private fun BoolDomainFields(
    key: String,
    domain: ParamDomain.Bool,
    onChange: (ParamSpec) -> Unit,
) {
    val label = stringResource(R.string.provider_session_default)
    LemmaField(label = label) {
        WireValueSelect(
            label = label,
            value = domain.defaultValue,
            options = BOOL_OPTIONS,
            unsetLabel = stringResource(R.string.provider_not_sent),
            onValueChange = { next -> onChange(ParamSpec(key, ParamDomain.Bool(next))) },
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun EnumDomainFields(
    key: String,
    catalogValues: List<String>,
    domain: ParamDomain.Enum,
    onChange: (ParamSpec) -> Unit,
) {
    val allChoices = catalogValues.ifEmpty { domain.values }
    val allowed = domain.values
    val defaultLabel = stringResource(R.string.provider_session_default)

    LemmaField(label = stringResource(R.string.provider_allowed_values)) {
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            allChoices.forEach { choice ->
                val active = choice in allowed
                val canToggleOff = !active || allowed.size > 1
                val interactionSource = remember { MutableInteractionSource() }
                Box(
                    modifier =
                        Modifier.heightIn(min = 48.dp)
                            .clip(LemmaTheme.shapes.md)
                            .background(
                                if (active) LemmaTheme.colors.selected else LemmaTheme.colors.fill
                            )
                            .border(
                                width = 1.dp,
                                color =
                                    if (active) LemmaTheme.colors.primary
                                    else LemmaTheme.colors.border,
                                shape = LemmaTheme.shapes.md,
                            )
                            .clickable(
                                enabled = canToggleOff,
                                interactionSource = interactionSource,
                                indication = LocalIndication.current,
                                role = Role.Checkbox,
                                onClick = {
                                    val next =
                                        if (active) allowed.filterNot { it == choice }
                                        else allChoices.filter { it in allowed || it == choice }
                                    val nextDefault = domain.defaultValue?.takeIf { it in next }
                                    onChange(ParamSpec(key, ParamDomain.Enum(next, nextDefault)))
                                },
                            )
                            .semantics { selected = active }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = choice,
                        style = LemmaTheme.typography.small.copy(fontFamily = LemmaMonoFontFamily),
                        color = LemmaTheme.colors.text,
                    )
                }
            }
        }
    }

    LemmaField(label = defaultLabel) {
        WireValueSelect(
            label = defaultLabel,
            value = domain.defaultValue,
            options = allowed.map { WireSelectOption(it, it) },
            unsetLabel = stringResource(R.string.provider_not_sent),
            onValueChange = { next -> onChange(ParamSpec(key, ParamDomain.Enum(allowed, next))) },
        )
    }
}
