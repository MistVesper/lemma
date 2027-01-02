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
import androidx.compose.ui.semantics.stateDescription
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.round

private const val HALF_POSITION = 0.5f

/**
 * Lemma-styled Material3 slider backed by [SliderState] across [valueRange] with [steps] stops.
 * With [wholePositions] the thumb can stand anywhere, but [onValueChange] receives only whole
 * positions. [valueText] is what accessibility services announce instead of the position, and a
 * [muted] slider stands for no value.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun LemmaSlider(
    value: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    steps: Int,
    label: String,
    onValueChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    wholePositions: Boolean = false,
    valueText: String? = null,
    muted: Boolean = false,
) {
    val clamped = value.coerceIn(valueRange.start, valueRange.endInclusive)
    val state = remember(valueRange, steps) { SliderState(clamped, steps, valueRange) }
    val isDragging = state.isDragging
    SideEffect {
        if (!isDragging && state.value != clamped) {
            state.value = clamped
        }
    }
    val colors = LemmaTheme.colors
    Slider(
        state = state,
        onValueChange = { next ->
            state.value = next
            onValueChange(
                if (wholePositions) wholePosition(clamped, next, state.isDragging) else next
            )
        },
        colors =
            SliderDefaults.colors(
                thumbColor = if (muted) colors.textTertiary else colors.primary,
                activeTrackColor = if (muted) colors.border else colors.primary,
                inactiveTrackColor = colors.border,
            ),
        modifier =
            modifier.semantics {
                contentDescription = label
                valueText?.let { stateDescription = it }
            },
    )
}

/**
 * The whole position a move from [current] to [next] picks: the nearest one while [dragging], else
 * at least the one after [current] in that direction, so that small keyboard and accessibility
 * steps make progress.
 */
internal fun wholePosition(current: Float, next: Float, dragging: Boolean): Float =
    when {
        dragging || next == current || abs(next - current) >= HALF_POSITION -> round(next)
        next > current -> floor(current) + 1f
        else -> ceil(current) - 1f
    }
