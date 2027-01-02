package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.IntegerTextField
import io.github.mistvesper.lemma.ui.components.LemmaSlider
import io.github.mistvesper.lemma.ui.components.formatContextWindow
import kotlin.math.ln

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

private val CONTEXT_WINDOW_STOPS: List<Long> =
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

/** Where the slider stands while the context window is unknown. */
private const val UNKNOWN_CONTEXT_WINDOW_STOP = STOP_128K

/** The largest count the engine stores, an unsigned 32-bit number. */
private val MAX_CONTEXT_WINDOW = UInt.MAX_VALUE.toLong()

/**
 * Where [tokens] stands among [CONTEXT_WINDOW_STOPS]: whole positions are stops, and a count
 * between two stops lies between them on a logarithmic scale.
 */
internal fun contextWindowPosition(tokens: Long): Float {
    val upper = CONTEXT_WINDOW_STOPS.indexOfFirst { it >= tokens }
    return when (upper) {
        -1 -> CONTEXT_WINDOW_STOPS.lastIndex.toFloat()
        0 -> 0f
        else -> {
            val floor = CONTEXT_WINDOW_STOPS[upper - 1].toDouble()
            val ceiling = CONTEXT_WINDOW_STOPS[upper].toDouble()
            (upper - ln(ceiling / tokens) / ln(ceiling / floor)).toFloat()
        }
    }
}

/**
 * The context window of a model: an exact token count with its short form above a slider, which
 * shows any count in place but picks only common sizes, and stands muted while [value] is unknown.
 */
@Composable
internal fun ContextWindowField(
    value: Long?,
    onChange: (Long?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val label = stringResource(R.string.provider_context_window)
    val unknown = stringResource(R.string.provider_context_window_unknown)
    val shortForm = value?.let(::formatContextWindow)

    Column(modifier = modifier.fillMaxWidth()) {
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
            IntegerTextField(
                value = value,
                min = 1L,
                max = MAX_CONTEXT_WINDOW,
                onCommit = onChange,
                placeholder = unknown,
                modifier = Modifier.width(160.dp).semantics { contentDescription = label },
                trailingContent =
                    shortForm?.let {
                        {
                            Text(
                                text = it,
                                style = LemmaTheme.typography.small,
                                color = LemmaTheme.colors.textSecondary,
                                modifier = Modifier.padding(end = 10.dp),
                            )
                        }
                    },
            )
        }
        LemmaSlider(
            value = contextWindowPosition(value ?: UNKNOWN_CONTEXT_WINDOW_STOP),
            valueRange = 0f..CONTEXT_WINDOW_STOPS.lastIndex.toFloat(),
            steps = 0,
            label = label,
            onValueChange = { onChange(CONTEXT_WINDOW_STOPS[it.toInt()]) },
            wholePositions = true,
            valueText = shortForm ?: unknown,
            muted = value == null,
        )
        Row(
            modifier = Modifier.fillMaxWidth().clearAndSetSemantics {},
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            CONTEXT_WINDOW_STOPS.forEach { stop ->
                val tick = formatContextWindow(stop)
                val isActive = tick == shortForm
                Text(
                    text = tick,
                    style =
                        LemmaTheme.typography.caption.copy(
                            fontWeight = if (isActive) FontWeight.SemiBold else null
                        ),
                    color =
                        if (isActive) LemmaTheme.colors.text else LemmaTheme.colors.textTertiary,
                    maxLines = 1,
                )
            }
        }
    }
}
