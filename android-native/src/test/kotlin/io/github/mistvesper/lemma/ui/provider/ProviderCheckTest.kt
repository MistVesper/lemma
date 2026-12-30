package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.sampleProvider
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class ProviderCheckTest {

    private val api = FakeLemmaApi()
    private val endpoint = sampleProvider("openai", "gpt-4o").endpoints.single()

    private fun TestScope.check(prepare: suspend () -> Boolean) =
        ProviderCheck(api, this, { endpoint }, { null }, prepare, { "key" })

    @Test
    fun clearingWhileEditsAreSavedGivesUpTheCheck() = runTest {
        val saved = CompletableDeferred<Boolean>()
        val check = check { saved.await() }

        check.run()
        advanceUntilIdle()
        assertEquals(CheckResult.Checking, check.result)
        check.clear()
        assertNull(check.result)
        saved.complete(true)
        advanceUntilIdle()

        assertNull(check.result)
        assertEquals(emptyList(), api.calls)
    }

    @Test
    fun aCheckStartedAfterClearingRunsAlone() = runTest {
        val saves = List(2) { CompletableDeferred<Boolean>() }
        val pending = saves.iterator()
        val check = check { pending.next().await() }

        check.run()
        advanceUntilIdle()
        check.clear()
        check.run()
        advanceUntilIdle()
        saves.first().complete(true)
        advanceUntilIdle()
        assertEquals(emptyList(), api.calls)

        saves.last().complete(true)
        advanceUntilIdle()
        assertEquals(CheckResult.Passed, check.result)
        assertEquals(listOf("checkProvider"), api.calls.map { it.name })
    }
}
