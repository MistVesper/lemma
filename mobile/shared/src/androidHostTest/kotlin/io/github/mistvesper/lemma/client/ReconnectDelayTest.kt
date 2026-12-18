package io.github.mistvesper.lemma.client

import kotlin.test.Test
import kotlin.test.assertEquals

class ReconnectDelayTest {

    @Test
    fun theWaitStartsAtTheBaseAndDoublesPerFailure() {
        assertEquals(500L, reconnectDelayMillis(500L, 1))
        assertEquals(1_000L, reconnectDelayMillis(500L, 2))
        assertEquals(8_000L, reconnectDelayMillis(500L, 5))
    }

    @Test
    fun theWaitStopsGrowingAtTenSeconds() {
        assertEquals(10_000L, reconnectDelayMillis(500L, 6))
        assertEquals(10_000L, reconnectDelayMillis(500L, 7))
        assertEquals(10_000L, reconnectDelayMillis(500L, 100))
        assertEquals(10_000L, reconnectDelayMillis(20_000L, 1))
    }
}
