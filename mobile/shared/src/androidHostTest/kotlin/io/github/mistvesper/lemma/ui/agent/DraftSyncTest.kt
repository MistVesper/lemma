package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.ClientFailure
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class DraftSyncTest {

    private val api = FakeLemmaApi()
    private val loaded = mutableListOf<String>()
    private val loadFailures = mutableListOf<ClientFailure>()
    private val saveFailures = mutableListOf<ClientFailure>()

    private fun TestScope.drafts() =
        DraftSync(
            api,
            this,
            onLoadFailed = { loadFailures += it },
            onSaveFailed = { saveFailures += it },
        )

    @Test
    fun theLastTextOfAKeyIsSavedAfterAQuietPeriodAndEmptyTextAtOnce() = runTest {
        val drafts = drafts()

        drafts.change("s1", "h")
        drafts.change("s1", "hi")
        drafts.change(null, "new")
        advanceTimeBy(DRAFT_SAVE_DELAY_MILLIS - 1)
        runCurrent()
        val early = api.draftWrites.toList()
        advanceTimeBy(1)
        runCurrent()
        drafts.change("s1", "hi!")
        drafts.change("s1", "")
        runCurrent()

        assertEquals(emptyList(), early)
        assertEquals(listOf("s1" to "hi", null to "new", "s1" to ""), api.draftWrites)
    }

    @Test
    fun aReadWaitsForTheQueuedSavesOfItsKey() = runTest {
        api.drafts["s1"] = "old"
        val gate = CompletableDeferred<Unit>()
        api.onSetDraft = { _, _ -> gate.await() }
        val drafts = drafts()

        drafts.change("s1", "new")
        drafts.open("s1") { loaded += it }
        runCurrent()
        val blocked = loaded.toList()
        gate.complete(Unit)
        runCurrent()

        assertEquals(emptyList(), blocked)
        assertEquals(listOf("new"), loaded)
        assertEquals(listOf<Pair<String?, String>>("s1" to "new"), api.draftWrites)
    }

    @Test
    fun onlyTheLatestOpenOfAnUnchangedKeyDeliversANonEmptyDraft() = runTest {
        api.drafts["s1"] = "stored"
        api.drafts["s2"] = "other"
        val drafts = drafts()

        drafts.open("s1") { loaded += "superseded: $it" }
        drafts.open("s2") { loaded += "changed: $it" }
        drafts.change("s2", "typed")
        runCurrent()
        drafts.open("s1") { loaded += it }
        runCurrent()
        drafts.change("s1", "stored")
        drafts.open(null) { loaded += "empty: $it" }
        runCurrent()

        assertEquals(listOf("stored"), loaded)
        assertEquals(listOf<Pair<String?, String>>("s2" to "typed"), api.draftWrites)
        assertEquals(emptyList(), loadFailures)
    }

    @Test
    fun aFailedReadIsReported() = runTest {
        api.onGetDraft = { throw ServiceException(engineDisconnectedFailure()) }
        val drafts = drafts()

        drafts.open("s1") { loaded += it }
        runCurrent()

        assertEquals(listOf(engineDisconnectedFailure()), loadFailures)
        assertEquals(emptyList(), loaded)
    }

    @Test
    fun aKeysFirstFailedSaveIsReportedUntilOneOfItsSavesSucceeds() = runTest {
        val gate = CompletableDeferred<Unit>()
        var failing = true
        api.onSetDraft = { _, text ->
            if (text == "slow") gate.await()
            if (failing) throw ServiceException(engineDisconnectedFailure())
        }
        val drafts = drafts()

        drafts.change("s1", "slow")
        drafts.flush()
        drafts.change("s1", "")
        gate.complete(Unit)
        runCurrent()
        val reported = saveFailures.toList()
        failing = false
        drafts.change("s1", "ok")
        drafts.flush()
        runCurrent()
        failing = true
        drafts.change("s1", "")
        runCurrent()

        assertEquals(listOf(engineDisconnectedFailure()), reported)
        assertEquals(listOf(engineDisconnectedFailure(), engineDisconnectedFailure()), saveFailures)
        assertEquals(
            listOf<Pair<String?, String>>("s1" to "slow", "s1" to "", "s1" to "ok", "s1" to ""),
            api.draftWrites,
        )
    }
}
