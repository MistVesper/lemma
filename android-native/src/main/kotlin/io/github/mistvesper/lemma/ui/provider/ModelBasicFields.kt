package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaSlider
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import io.github.mistvesper.lemma.ui.components.formatContextWindow
import kotlin.math.abs
import kotlin.math.ln
import kotlin.math.roundToInt

private const val STOP_4K = 4096L
private const val STOP_8K = 8192L
private const val STOP_16K = 16_384L
private const val STOP_32K = 32_768L
private const val STOP_64K = 65_536L
private const val STOP_128K = 131_072L
private const val STOP_200K = 200_000L
private const val STOP_1M = 1_048_576L
private const val STOP_2M = 2_097_152L
private const val STOP_4M = 4_194_304L

internal val CONTEXT_WINDOW_STOPS: List<Long> =
    listOf(
        STOP_4K,
        STOP_8K,
        STOP_16K,
        STOP_32K,
        STOP_64K,
        STOP_128K,
        STOP_200K,
        STOP_1M,
        STOP_2M,
        STOP_4M,
    )

private const val UNKNOWN_CONTEXT_WINDOW_STOP = STOP_128K
private const val SLIDER_TICK_OFFSET = 2

/** Index of the stop nearest [value] on a logarithmic scale. */
internal fun nearestContextWindowStop(value: Long): Int {
    val safe = value.coerceAtLeast(1L).toDouble()
    return CONTEXT_WINDOW_STOPS.indices.minBy { index ->
        abs(ln(CONTEXT_WINDOW_STOPS[index].toDouble() / safe))
    }
}

/** Editable metadata of a model draft: display name, vendor, release date, and context window. */
@Composable
internal fun ModelBasicFields(
    model: Model,
    baseUrl: String,
    onChange: (Model) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(20.dp)) {
        LemmaField(label = stringResource(R.string.provider_model_name)) {
            LemmaTextField(
                value = model.name,
                onValueChange = { onChange(model.copy(name = it)) },
                placeholder = model.id,
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            LemmaField(
                label = stringResource(R.string.provider_model_vendor),
                modifier = Modifier.weight(1f),
            ) {
                ModelVendorSelector(
                    modelId = model.id,
                    baseUrl = baseUrl,
                    vendor = model.vendor,
                    onChange = { onChange(model.copy(vendor = it)) },
                )
            }
            LemmaField(
                label = stringResource(R.string.provider_release_date),
                modifier = Modifier.weight(1f),
            ) {
                LemmaTextField(
                    value = model.releaseDate,
                    onValueChange = { onChange(model.copy(releaseDate = it)) },
                    placeholder = "YYYY-MM-DD",
                )
            }
        }
        ContextWindowEditor(
            value = model.contextWindow,
            onChange = { onChange(model.copy(contextWindow = it)) },
        )
    }
}

/** A slider over common sizes below an exact token count with its short form. */
@Composable
private fun ContextWindowEditor(value: Long?, onChange: (Long?) -> Unit) {
    val label = stringResource(R.string.provider_context_window)
    var text by remember(value) { mutableStateOf(value?.toString().orEmpty()) }
    val stopIndex = nearestContextWindowStop(value ?: UNKNOWN_CONTEXT_WINDOW_STOP)

    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = label,
                style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
                color = LemmaTheme.colors.text,
                modifier = Modifier.weight(1f),
            )
            LemmaTextField(
                value = text,
                onValueChange = { raw ->
                    text = raw
                    val trimmed = raw.trim()
                    if (trimmed.isEmpty()) {
                        onChange(null)
                    } else {
                        trimmed.toLongOrNull()?.takeIf { it >= 1L }?.let(onChange)
                    }
                },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.width(160.dp).semantics { contentDescription = label },
                trailingContent =
                    value?.let {
                        {
                            Text(
                                text = formatContextWindow(it),
                                style = LemmaTheme.typography.small,
                                color = LemmaTheme.colors.textSecondary,
                                modifier = Modifier.padding(end = 10.dp),
                            )
                        }
                    },
            )
        }
        LemmaSlider(
            value = stopIndex.toFloat(),
            valueRange = 0f..CONTEXT_WINDOW_STOPS.lastIndex.toFloat(),
            steps = CONTEXT_WINDOW_STOPS.size - SLIDER_TICK_OFFSET,
            label = label,
            onValueChange = { position ->
                val index = position.roundToInt().coerceIn(0, CONTEXT_WINDOW_STOPS.lastIndex)
                onChange(CONTEXT_WINDOW_STOPS[index])
            },
        )
        Row(
            modifier = Modifier.fillMaxWidth().clearAndSetSemantics {},
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            CONTEXT_WINDOW_STOPS.forEach { stop ->
                Text(
                    text = formatContextWindow(stop),
                    style = LemmaTheme.typography.caption,
                    color = LemmaTheme.colors.textTertiary,
                    maxLines = 1,
                )
            }
        }
    }
}
