package io.github.mistvesper.lemma.network

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.test.runTest
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLog

@RunWith(RobolectricTestRunner::class)
class EngineCloseTest {

    @Test
    fun aFailureWhileClosingIsLoggedInsteadOfPropagating() = runTest {
        closeQuietly { throw IllegalStateException("the engine is still running") }

        val logged = ShadowLog.getLogsForTag(ENGINE_CLOSE_LOG_TAG).single()
        assertEquals("Closing the engine failed", logged.msg)
        assertEquals("the engine is still running", logged.throwable?.message)
    }

    @Test
    fun cancellingWhileClosingCancelsTheClose() = runTest {
        assertFailsWith<CancellationException> {
            closeQuietly { throw CancellationException("stopped") }
        }

        assertEquals(emptyList(), ShadowLog.getLogsForTag(ENGINE_CLOSE_LOG_TAG))
    }
}
