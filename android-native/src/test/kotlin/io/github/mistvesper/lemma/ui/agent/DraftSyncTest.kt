package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.answeredFailure
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.surface.ClientFailure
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

    @Test
    fun theLatestTextOfAKeyIsKnownBeforeAndAfterItsSaveAndOnceItIsRead() = runTest {
        api.drafts["s2"] = "stored"
        val drafts = drafts()
        val unknown = drafts.textOf("s2")

        drafts.change("s1", "typed")
        val waiting = drafts.textOf("s1")
        drafts.open("s2") { loaded += it }
        runCurrent()

        assertEquals(
            listOf("", "typed", "typed", "stored"),
            listOf(unknown, waiting, drafts.textOf("s1"), drafts.textOf("s2")),
        )
    }

    @Test
    fun aForgottenKeyLosesItsDraftAndIgnoresLaterChanges() = runTest {
        val drafts = drafts()

        drafts.change("s1", "typed")
        drafts.forget("s1")
        drafts.change("s1", "late")
        drafts.flush()
        runCurrent()

        assertEquals("", drafts.textOf("s1"))
        assertEquals(emptyList(), api.draftWrites)
    }

    @Test
    fun aForgottenKeyIgnoresTheOutcomeOfItsStartedSave() = runTest {
        val gate = CompletableDeferred<Unit>()
        api.onSetDraft = { _, _ ->
            gate.await()
            throw ServiceException(answeredFailure(FailureReason.SessionNotFound))
        }
        val drafts = drafts()

        drafts.change("s1", "started")
        drafts.flush()
        drafts.change("s1", "")
        drafts.forget("s1")
        gate.complete(Unit)
        runCurrent()

        assertEquals("", drafts.textOf("s1"))
        assertEquals(listOf<Pair<String?, String>>("s1" to "started"), api.draftWrites)
        assertEquals(emptyList(), saveFailures)
    }

    @Test
    fun theTextOfAFailedSaveStaysTheDraftUntilItIsSaved() = runTest {
        api.drafts["s1"] = "old"
        var failing = true
        api.onSetDraft = { _, _ ->
            if (failing) throw ServiceException(engineDisconnectedFailure())
        }
        val drafts = drafts()

        drafts.change("s1", "important")
        drafts.flush()
        runCurrent()
        assertEquals("important", drafts.textOf("s1"))

        drafts.open("s1") { loaded += it }
        runCurrent()
        assertEquals(listOf("important"), loaded)

        failing = false
        drafts.change("s1", "important!")
        drafts.change("s1", "important")
        drafts.flush()
        runCurrent()
        assertEquals("important", api.drafts["s1"])
        assertEquals(
            listOf<Pair<String?, String>>("s1" to "important", "s1" to "important"),
            api.draftWrites,
        )
        assertEquals(listOf(engineDisconnectedFailure()), saveFailures)
    }

    @Test
    fun aClearedDraftWhoseSaveFailedStaysClearedWhenItsSessionReopens() = runTest {
        api.drafts["s1"] = "old"
        api.onSetDraft = { _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        val drafts = drafts()

        drafts.change("s1", "")
        drafts.open("s1") { loaded += it }
        runCurrent()

        assertEquals("", drafts.textOf("s1"))
        assertEquals(emptyList(), loaded)
    }

    @Test
    fun aDraftOfAnotherClientReplacesAnUnsavedChangeWithoutASave() = runTest {
        val drafts = drafts()

        drafts.change("s1", "mine")
        drafts.adopt("s1", "theirs")
        drafts.change("s1", "theirs")
        drafts.change("s2", "dropped")
        drafts.cancel("s2")
        advanceTimeBy(DRAFT_SAVE_DELAY_MILLIS + 1)

        assertEquals("theirs", drafts.textOf("s1"))
        assertEquals(emptyList(), api.draftWrites)
    }

    @Test
    fun aSaveRefusedForAnotherClientsControlIsNotReported() = runTest {
        api.onSetDraft = { _, _ ->
            throw ServiceException(answeredFailure(FailureReason.SessionControlledElsewhere))
        }
        val drafts = drafts()

        drafts.change("s1", "mine")
        drafts.flush()
        drafts.awaitQueued("s1")

        assertEquals(listOf<Pair<String?, String>>("s1" to "mine"), api.draftWrites)
        assertEquals(emptyList(), saveFailures)

        api.onSetDraft = { _, _ -> }
        drafts.change("s1", "mine")
        drafts.flush()
        runCurrent()
        assertEquals("mine", api.drafts["s1"])
    }
}
