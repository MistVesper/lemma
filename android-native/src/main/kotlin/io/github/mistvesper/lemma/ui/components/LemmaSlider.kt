package io.github.mistvesper.lemma.ui.components

import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import io.github.mistvesper.lemma.theme.LemmaTheme

/** Lemma-styled Material3 slider backed by [SliderState] across [valueRange] with [steps] stops. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun LemmaSlider(
    value: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    steps: Int,
    label: String,
    onValueChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val clamped = value.coerceIn(valueRange.start, valueRange.endInclusive)
    val state = remember(valueRange, steps) { SliderState(clamped, steps, valueRange) }
    SideEffect {
        if (!state.isDragging && state.value != clamped) {
            state.value = clamped
        }
    }
    Slider(
        state = state,
        onValueChange = { next ->
            state.value = next
            onValueChange(next)
        },
        colors =
            SliderDefaults.colors(
                thumbColor = LemmaTheme.colors.primary,
                activeTrackColor = LemmaTheme.colors.primary,
                inactiveTrackColor = LemmaTheme.colors.border,
            ),
        modifier = modifier.semantics { contentDescription = label },
    )
}
