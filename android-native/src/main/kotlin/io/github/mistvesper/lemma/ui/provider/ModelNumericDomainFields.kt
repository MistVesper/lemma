package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.ui.components.DecimalTextField
import io.github.mistvesper.lemma.ui.components.IntegerTextField
import io.github.mistvesper.lemma.ui.components.LemmaField

/**
 * The default value of a [ParamDomain.IntRange] parameter above the bounds its model accepts. A
 * count that starts at 1 has only an upper limit, and an integer without bounds in the [template]
 * shows none.
 */
@Composable
internal fun IntRangeDomainFields(
    key: String,
    domain: ParamDomain.IntRange,
    template: ParamDomain.IntRange?,
    onChange: (ParamSpec) -> Unit,
    modifier: Modifier = Modifier,
) {
    val floor = template?.min
    val low = domain.min ?: floor
    val noLimit = stringResource(R.string.provider_no_limit)
    val update = { next: ParamDomain.IntRange -> onChange(ParamSpec(key, next)) }

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        LemmaField(label = stringResource(R.string.provider_default_value)) {
            IntegerTextField(
                value = domain.defaultValue,
                min = low,
                max = domain.max,
                placeholder = stringResource(R.string.provider_not_sent),
                onCommit = { update(domain.copy(defaultValue = it)) },
            )
        }
        if (low != null) {
            if (floor != 1L) {
                LemmaField(label = stringResource(R.string.provider_range_min)) {
                    IntegerTextField(
                        value = domain.min,
                        min = floor,
                        max = domain.max,
                        placeholder = noLimit,
                        onCommit = { update(domain.copy(min = it ?: floor)) },
                    )
                }
            }
            LemmaField(
                label =
                    stringResource(
                        if (floor == 1L) R.string.provider_upper_limit
                        else R.string.provider_range_max
                    )
            ) {
                IntegerTextField(
                    value = domain.max,
                    min = low,
                    max = null,
                    placeholder = noLimit,
                    onCommit = { update(domain.copy(max = it)) },
                )
            }
        }
    }
}

/** The default value of a [ParamDomain.FloatRange] parameter above the bounds its model accepts. */
@Composable
internal fun FloatRangeDomainFields(
    key: String,
    domain: ParamDomain.FloatRange,
    template: ParamDomain.FloatRange?,
    onChange: (ParamSpec) -> Unit,
    modifier: Modifier = Modifier,
) {
    val update = { next: ParamDomain.FloatRange -> onChange(ParamSpec(key, next)) }

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        LemmaField(label = stringResource(R.string.provider_default_value)) {
            DecimalTextField(
                value = domain.defaultValue,
                min = domain.min,
                max = domain.max,
                placeholder = stringResource(R.string.provider_not_sent),
                onCommit = { update(domain.copy(defaultValue = it)) },
            )
        }
        LemmaField(label = stringResource(R.string.provider_range_min)) {
            DecimalTextField(
                value = domain.min,
                min = template?.min,
                max = domain.max,
                onCommit = { next -> next?.let { update(domain.copy(min = it)) } },
            )
        }
        LemmaField(label = stringResource(R.string.provider_range_max)) {
            DecimalTextField(
                value = domain.max,
                min = domain.min,
                max = template?.max,
                onCommit = { next -> next?.let { update(domain.copy(max = it)) } },
            )
        }
    }
}

/** Maximum-sequence-count editor for [ParamDomain.StringList] parameters. */
@Composable
internal fun StringListDomainFields(
    key: String,
    domain: ParamDomain.StringList,
    onChange: (ParamSpec) -> Unit,
    modifier: Modifier = Modifier,
) {
    LemmaField(label = stringResource(R.string.provider_max_sequences), modifier = modifier) {
        IntegerTextField(
            value = domain.maxItems.toLong(),
            min = 1L,
            max = Int.MAX_VALUE.toLong(),
            onCommit = { next ->
                next?.let { onChange(ParamSpec(key, ParamDomain.StringList(it.toInt()))) }
            },
        )
    }
}
