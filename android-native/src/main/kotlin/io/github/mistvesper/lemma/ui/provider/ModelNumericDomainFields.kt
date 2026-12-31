package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaTextField

/** Numeric bounds and default editors for [ParamDomain.IntRange] parameters. */
@Composable
internal fun IntRangeDomainFields(
    key: String,
    domain: ParamDomain.IntRange,
    template: ParamDomain.IntRange?,
    onChange: (ParamSpec) -> Unit,
    modifier: Modifier = Modifier,
) {
    val floor = template?.min
    val unbounded = floor == null && domain.min == null
    val noLimit = stringResource(R.string.provider_no_limit)
    val notSent = stringResource(R.string.provider_not_sent)

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (!unbounded) {
            if (floor != 1L) {
                LongInputRow(
                    label = stringResource(R.string.provider_range_min),
                    value = domain.min,
                    placeholder = noLimit,
                    onChange = { nextMin ->
                        val resolved = nextMin ?: floor
                        val clamped =
                            resolved?.coerceIn(
                                floor ?: Long.MIN_VALUE,
                                domain.max ?: Long.MAX_VALUE,
                            )
                        onChange(ParamSpec(key, domain.copy(min = clamped)))
                    },
                )
            }
            LongInputRow(
                label =
                    stringResource(
                        if (floor == 1L) R.string.provider_upper_limit
                        else R.string.provider_range_max
                    ),
                value = domain.max,
                placeholder = noLimit,
                onChange = { nextMax ->
                    val low = domain.min ?: floor ?: Long.MIN_VALUE
                    onChange(ParamSpec(key, domain.copy(max = nextMax?.coerceAtLeast(low))))
                },
            )
        }
        LongInputRow(
            label = stringResource(R.string.provider_session_default),
            value = domain.defaultValue,
            placeholder = notSent,
            onChange = { nextDef ->
                val low = domain.min ?: floor ?: Long.MIN_VALUE
                val high = domain.max ?: Long.MAX_VALUE
                onChange(ParamSpec(key, domain.copy(defaultValue = nextDef?.coerceIn(low, high))))
            },
        )
    }
}

/** Numeric bounds and default editors for [ParamDomain.FloatRange] parameters. */
@Composable
internal fun FloatRangeDomainFields(
    key: String,
    domain: ParamDomain.FloatRange,
    template: ParamDomain.FloatRange?,
    onChange: (ParamSpec) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        DoubleInputRow(
            label = stringResource(R.string.provider_range_min),
            value = domain.min,
            placeholder = "",
            onChange = { nextMin ->
                if (nextMin != null) {
                    val low = template?.min ?: Double.NEGATIVE_INFINITY
                    onChange(ParamSpec(key, domain.copy(min = nextMin.coerceIn(low, domain.max))))
                }
            },
        )
        DoubleInputRow(
            label = stringResource(R.string.provider_range_max),
            value = domain.max,
            placeholder = "",
            onChange = { nextMax ->
                if (nextMax != null) {
                    val high = template?.max ?: Double.POSITIVE_INFINITY
                    onChange(ParamSpec(key, domain.copy(max = nextMax.coerceIn(domain.min, high))))
                }
            },
        )
        DoubleInputRow(
            label = stringResource(R.string.provider_session_default),
            value = domain.defaultValue,
            placeholder = stringResource(R.string.provider_not_sent),
            onChange = { nextDef ->
                val clamped = nextDef?.coerceIn(domain.min, domain.max)
                onChange(ParamSpec(key, domain.copy(defaultValue = clamped)))
            },
        )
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
    LongInputRow(
        label = stringResource(R.string.provider_max_sequences),
        value = domain.maxItems.toLong(),
        placeholder = "",
        onChange = { next ->
            if (next != null && next >= 1L) {
                onChange(ParamSpec(key, ParamDomain.StringList(next.toInt())))
            }
        },
        modifier = modifier,
    )
}

@Composable
private fun LongInputRow(
    label: String,
    value: Long?,
    placeholder: String,
    onChange: (Long?) -> Unit,
    modifier: Modifier = Modifier,
) {
    var text by remember(value) { mutableStateOf(value?.toString().orEmpty()) }
    LemmaField(label = label, modifier = modifier) {
        LemmaTextField(
            value = text,
            onValueChange = { raw ->
                text = raw
                val trimmed = raw.trim()
                if (trimmed.isEmpty()) onChange(null) else trimmed.toLongOrNull()?.let(onChange)
            },
            placeholder = placeholder,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
        )
    }
}

@Composable
private fun DoubleInputRow(
    label: String,
    value: Double?,
    placeholder: String,
    onChange: (Double?) -> Unit,
    modifier: Modifier = Modifier,
) {
    var text by remember(value) { mutableStateOf(value?.toString().orEmpty()) }
    LemmaField(label = label, modifier = modifier) {
        LemmaTextField(
            value = text,
            onValueChange = { raw ->
                text = raw
                val trimmed = raw.trim()
                if (trimmed.isEmpty()) onChange(null) else trimmed.toDoubleOrNull()?.let(onChange)
            },
            placeholder = placeholder,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
        )
    }
}
