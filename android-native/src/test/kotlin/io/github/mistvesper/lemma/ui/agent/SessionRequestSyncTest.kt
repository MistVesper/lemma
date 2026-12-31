package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.core.Failure
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.ParamState
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.core.WebSearchMode
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest

@OptIn(ExperimentalCoroutinesApi::class)
class SessionRequestSyncTest {

    @Test
    fun loadsOptimisticallyUpdatesSerializesAndHandlesControlLossAndForget() = runTest {
        val api = FakeLemmaApi()
        val stored =
            SessionSettings(
                model = null,
                webSearchMode = WebSearchMode.TOOL,
                params = mapOf("ep/m" to mapOf("temperature" to ParamState.Float(true, 0.4))),
            )
        api.sessionSettings["s1"] = stored
        val loadFailures = mutableListOf<ClientFailure>()
        val saveFailures = mutableListOf<ClientFailure>()
        val sync =
            SessionRequestSync(
                api = api,
                scope = this,
                onLoadFailed = { loadFailures += it },
                onSaveFailed = { saveFailures += it },
            )

        sync.open("s1")
        runCurrent()
        assertEquals(stored, sync.current)

        val gate = CompletableDeferred<Unit>()
        api.onSetSessionSettings = { _, _ -> gate.await() }
        val first = stored.copy(webSearchMode = WebSearchMode.OFF)
        val second = stored.copy(webSearchMode = WebSearchMode.BUILTIN)
        sync.change("s1", first)
        sync.change("s1", second)
        assertEquals(second, sync.current)
        gate.complete(Unit)
        runCurrent()

        assertEquals(
            listOf<Pair<String?, SessionSettings>>("s1" to first, "s1" to second),
            api.sessionSettingsWrites,
        )
        assertEquals(second, api.sessionSettings["s1"])

        val elsewhere =
            ClientFailure.Answered(Failure(FailureReason.SessionControlledElsewhere, ""))
        api.onSetSessionSettings = { _, _ -> throw ServiceException(elsewhere) }
        sync.change("s1", first)
        runCurrent()
        assertTrue(saveFailures.isEmpty())

        api.onSetSessionSettings = { _, _ -> throw ServiceException(engineDisconnectedFailure()) }
        sync.change("s1", second)
        runCurrent()
        assertEquals(listOf(engineDisconnectedFailure()), saveFailures)

        sync.forget("s1")
        assertEquals(EMPTY_SESSION_SETTINGS, sync.current)
        assertTrue(loadFailures.isEmpty())
    }

    @Test
    fun clearsNewSessionSettingsOnlyWhenUnchangedSinceSnapshot() = runTest {
        val api = FakeLemmaApi()
        val sync =
            SessionRequestSync(
                api = api,
                scope = this,
                onLoadFailed = {},
                onSaveFailed = {},
            )
        val snapshot = EMPTY_SESSION_SETTINGS.copy(model = ModelChoice("ep", "m1"))
        sync.open(null)
        sync.change(null, snapshot)
        runCurrent()

        val newer = withSessionModel(snapshot, ModelChoice("ep", "m2"))
        sync.change(null, newer)
        runCurrent()
        assertFalse(sync.clearNewSessionIfUnchanged(snapshot, isNewSessionActive = true))
        runCurrent()
        assertEquals(newer, sync.current)

        assertTrue(sync.clearNewSessionIfUnchanged(newer, isNewSessionActive = true))
        runCurrent()
        assertEquals(EMPTY_SESSION_SETTINGS, sync.current)
        assertTrue(
            sync.clearNewSessionIfUnchanged(EMPTY_SESSION_SETTINGS, isNewSessionActive = true)
        )
        sync.awaitQueued("nonexistent")
    }
}
