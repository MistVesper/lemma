package io.github.mistvesper.lemma.ui.components

import java.util.Locale
import kotlin.math.round

private const val BINARY_BASE = 1024L
private const val DECIMAL_BASE = 1000L
private const val ONE_DECIMAL_SCALE = 10.0

/**
 * Formats [tokens] as a compact count such as `200K` or `1M`, using binary units when [tokens] is a
 * multiple of 1024 but not of 1000 (`131072` formats as `128K`) and the full count below 1000.
 */
internal fun formatContextWindow(tokens: Long): String {
    if (tokens < DECIMAL_BASE) return tokens.toString()
    val base =
        if (tokens % DECIMAL_BASE != 0L && tokens % BINARY_BASE == 0L) {
            BINARY_BASE.toDouble()
        } else {
            DECIMAL_BASE.toDouble()
        }
    val mega = base * base
    val (value, unit) =
        if (tokens.toDouble() >= mega) {
            (tokens.toDouble() / mega) to "M"
        } else {
            (tokens.toDouble() / base) to "K"
        }
    val rounded = round(value * ONE_DECIMAL_SCALE) / ONE_DECIMAL_SCALE
    val text =
        if (rounded % 1.0 == 0.0) {
            rounded.toLong().toString()
        } else {
            String.format(Locale.US, "%.1f", rounded)
        }
    return "$text$unit"
}
