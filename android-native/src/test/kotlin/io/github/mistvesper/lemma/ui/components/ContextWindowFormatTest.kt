package io.github.mistvesper.lemma.ui.components

import kotlin.test.Test
import kotlin.test.assertEquals

class ContextWindowFormatTest {

    @Test
    fun formatsBinaryAndDecimalTokenCountsCompactly() {
        assertEquals("4K", formatContextWindow(4096L))
        assertEquals("128K", formatContextWindow(131_072L))
        assertEquals("200K", formatContextWindow(200_000L))
        assertEquals("1M", formatContextWindow(1_048_576L))
        assertEquals("2M", formatContextWindow(2_097_152L))
        assertEquals("1.5M", formatContextWindow(1_500_000L))
        assertEquals("1K", formatContextWindow(1000L))
    }

    @Test
    fun countsBelowAThousandStayInFull() {
        assertEquals("999", formatContextWindow(999L))
        assertEquals("1", formatContextWindow(1L))
    }
}
