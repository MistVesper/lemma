package io.github.mistvesper.lemma.ui.components

import kotlin.test.Test
import kotlin.test.assertEquals

class LemmaSliderTest {

    @Test
    fun aDragPicksTheNearestWholePosition() {
        assertEquals(6f, wholePosition(current = 6.4f, next = 6.45f, dragging = true))
        assertEquals(7f, wholePosition(current = 6.4f, next = 6.6f, dragging = true))
    }

    @Test
    fun aSmallStepReachesTheNeighborInItsDirection() {
        assertEquals(7f, wholePosition(current = 6.4f, next = 6.5f, dragging = false))
        assertEquals(6f, wholePosition(current = 6.4f, next = 6.3f, dragging = false))
        assertEquals(6f, wholePosition(current = 5f, next = 5.1f, dragging = false))
        assertEquals(4f, wholePosition(current = 5f, next = 4.9f, dragging = false))
        assertEquals(5f, wholePosition(current = 5f, next = 5f, dragging = false))
        assertEquals(2f, wholePosition(current = 5f, next = 2.2f, dragging = false))
    }
}
