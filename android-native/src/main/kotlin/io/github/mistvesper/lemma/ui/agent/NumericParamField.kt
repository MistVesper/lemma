package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.ui.components.LemmaSlider
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import kotlin.math.round
import kotlin.math.roundToLong

private const val MAX_DISCRETE_SLIDER_STEPS = 100

/** Slider (when bounded) beside an exact integer text field for an `Int` request parameter. */
@Composable
internal fun IntParamField(
    label: String,
    value: Long,
    min: Long?,
    max: Long?,
    step: Double,
    onChange: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    var text by remember(value) { mutableStateOf(value.toString()) }
    Row(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (min != null && max != null && max > min) {
            LemmaSlider(
                value = value.toFloat(),
                valueRange = min.toFloat()..max.toFloat(),
                steps = sliderSteps(min.toDouble(), max.toDouble(), step),
                label = label,
                onValueChange = { raw ->
                    val snapped = snapValue(raw.toDouble(), min.toDouble(), step).roundToLong()
                    val clamped = snapped.coerceIn(min, max)
                    text = clamped.toString()
                    onChange(clamped)
                },
                modifier = Modifier.weight(1f),
            )
        }
        LemmaTextField(
            value = text,
            onValueChange = { raw ->
                text = raw
                raw.trim().toLongOrNull()?.let { parsed ->
                    val low = min ?: Long.MIN_VALUE
                    val high = max ?: Long.MAX_VALUE
                    onChange(parsed.coerceIn(low, high))
                }
            },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.width(120.dp),
        )
    }
}

/** Slider beside an exact decimal text field for a `Float` request parameter. */
@Composable
internal fun FloatParamField(
    label: String,
    value: Double,
    min: Double,
    max: Double,
    step: Double,
    onChange: (Double) -> Unit,
    modifier: Modifier = Modifier,
) {
    var text by remember(value) { mutableStateOf(value.toString()) }
    Row(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (max > min) {
            LemmaSlider(
                value = value.toFloat(),
                valueRange = min.toFloat()..max.toFloat(),
                steps = sliderSteps(min, max, step),
                label = label,
                onValueChange = { raw ->
                    val snapped = snapValue(raw.toDouble(), min, step).coerceIn(min, max)
                    text = snapped.toString()
                    onChange(snapped)
                },
                modifier = Modifier.weight(1f),
            )
        }
        LemmaTextField(
            value = text,
            onValueChange = { raw ->
                text = raw
                raw.trim().toDoubleOrNull()?.let { parsed ->
                    onChange(parsed.coerceIn(min, max))
                }
            },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
            modifier = Modifier.width(120.dp),
        )
    }
}

private fun sliderSteps(min: Double, max: Double, step: Double): Int {
    if (step <= 0.0 || max <= min) return 0
    val intervals = round((max - min) / step).toInt()
    return if (intervals in 2..MAX_DISCRETE_SLIDER_STEPS) intervals - 1 else 0
}

private fun snapValue(raw: Double, min: Double, step: Double): Double =
    if (step <= 0.0) raw else min + round((raw - min) / step) * step
