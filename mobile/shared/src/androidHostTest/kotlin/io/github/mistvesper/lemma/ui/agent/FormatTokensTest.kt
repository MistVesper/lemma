package io.github.mistvesper.lemma.ui.agent

import kotlin.test.Test
import kotlin.test.assertEquals

class FormatTokensTest {

    @Test
    fun countsReadInTheLargestFittingUnit() {
        assertEquals(
            listOf("0", "999", "1k", "1.2k", "12.3k", "128k", "1M", "1.5M", "200M"),
            listOf(0L, 999, 1_000, 1_234, 12_345, 128_000, 1_000_000, 1_480_000, 200_000_000)
                .map(::formatTokens),
        )
    }

    @Test
    fun countsThatRoundUpToTheNextUnitUseIt() {
        assertEquals(
            listOf("100k", "999k", "1M", "1M"),
            listOf(99_960L, 999_499, 999_500, 1_049_000).map(::formatTokens),
        )
    }
}
