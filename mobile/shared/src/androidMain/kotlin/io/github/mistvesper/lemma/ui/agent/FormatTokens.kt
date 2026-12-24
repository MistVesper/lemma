package io.github.mistvesper.lemma.ui.agent

private const val THOUSAND = 1_000L
private const val MILLION = 1_000_000L
private const val TENTHS = 10L

/** Units from which a count drops its decimal. */
private const val WHOLE_UNITS = 100L

/** Formats a token [count] as 950, 1.2k, 128k, or 1.5M. */
internal fun formatTokens(count: Long): String =
    when {
        count < THOUSAND -> "$count"
        rounded(count, THOUSAND) < THOUSAND -> scaled(count, THOUSAND) + "k"
        else -> scaled(count, MILLION) + "M"
    }

private fun scaled(count: Long, unit: Long): String {
    if (count >= WHOLE_UNITS * unit) return "${rounded(count, unit)}"
    val tenths = rounded(count * TENTHS, unit)
    val decimal = tenths % TENTHS
    return if (decimal == 0L) "${tenths / TENTHS}" else "${tenths / TENTHS}.$decimal"
}

private fun rounded(value: Long, unit: Long): Long = (value + unit / 2) / unit
