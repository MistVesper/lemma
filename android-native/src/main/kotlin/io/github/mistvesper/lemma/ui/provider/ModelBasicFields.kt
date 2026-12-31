package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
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

/**
 * Identity fields of a model draft: fixed ID, display name, vendor, release date, and context
 * window.
 */
@Composable
internal fun ModelBasicFields(
    model: Model,
    onChange: (Model) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        LemmaField(
            label = stringResource(R.string.provider_model_id),
            description = stringResource(R.string.provider_model_id_desc),
        ) {
            LemmaTextField(
                value = model.id,
                onValueChange = {},
                enabled = false,
                textStyle = LemmaTheme.typography.body.copy(fontFamily = LemmaMonoFontFamily),
            )
        }
        LemmaField(label = stringResource(R.string.provider_model_name)) {
            LemmaTextField(
                value = model.name,
                onValueChange = { onChange(model.copy(name = it)) },
                placeholder = model.id,
            )
        }
        LemmaField(label = stringResource(R.string.provider_model_vendor)) {
            ModelVendorSelector(
                vendor = model.vendor,
                onChange = { onChange(model.copy(vendor = it)) },
            )
        }
        LemmaField(label = stringResource(R.string.provider_release_date)) {
            LemmaTextField(
                value = model.releaseDate,
                onValueChange = { onChange(model.copy(releaseDate = it)) },
                placeholder = "YYYY-MM-DD",
            )
        }
        ContextWindowEditor(
            value = model.contextWindow,
            onChange = { onChange(model.copy(contextWindow = it)) },
        )
    }
}

@Composable
private fun ContextWindowEditor(value: Long?, onChange: (Long?) -> Unit) {
    val label = stringResource(R.string.provider_context_window)
    var text by remember(value) { mutableStateOf(value?.toString().orEmpty()) }
    val stopIndex = nearestContextWindowStop(value ?: UNKNOWN_CONTEXT_WINDOW_STOP)

    LemmaField(label = label) {
        Column(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                LemmaSlider(
                    value = stopIndex.toFloat(),
                    valueRange = 0f..CONTEXT_WINDOW_STOPS.lastIndex.toFloat(),
                    steps = CONTEXT_WINDOW_STOPS.size - SLIDER_TICK_OFFSET,
                    label = label,
                    onValueChange = { position ->
                        val picked =
                            CONTEXT_WINDOW_STOPS[
                                position.roundToInt().coerceIn(0, CONTEXT_WINDOW_STOPS.lastIndex)]
                        text = picked.toString()
                        onChange(picked)
                    },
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
                    modifier = Modifier.width(120.dp),
                )
            }
            Spacer(modifier = Modifier.height(4.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                CONTEXT_WINDOW_STOPS.forEach { stop ->
                    Text(
                        text = formatContextWindow(stop),
                        style = LemmaTheme.typography.caption,
                        color = LemmaTheme.colors.textTertiary,
                    )
                }
            }
        }
    }
}
