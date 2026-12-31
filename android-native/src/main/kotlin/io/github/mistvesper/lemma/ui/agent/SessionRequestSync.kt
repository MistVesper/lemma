package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * Engine persistence of per-session request settings keyed by session ID, null for the session not
 * created yet: updates UI state optimistically, serializes reads and saves per key, finishes
 * started saves after [scope] cancels, and drops saves refused because another client controls the
 * session.
 */
internal class SessionRequestSync(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val onLoadFailed: (ClientFailure) -> Unit,
    private val onSaveFailed: (ClientFailure) -> Unit,
) {
    private val entries = mutableMapOf<String?, SessionRequestEntry>()
    private var activeKey: String? = null
    private var opened = 0

    var current by mutableStateOf(EMPTY_SESSION_SETTINGS)
        private set

    /** The latest request settings known for [sessionId]; empty when none are stored. */
    fun settingsOf(sessionId: String?): SessionSettings =
        entries[sessionId]?.settings ?: EMPTY_SESSION_SETTINGS

    /** Switches the active session key to [sessionId] and loads its stored settings from engine. */
    fun open(sessionId: String?) {
        activeKey = sessionId
        val generation = ++opened
        val entry = entryOf(sessionId)
        if (entry.state == RequestSettingsState.Forgotten) {
            current = EMPTY_SESSION_SETTINGS
            return
        }
        current = entry.settings
        val revision = entry.revision
        scope.launch {
            val loaded =
                try {
                    entry.queue.withLock { api.getSessionSettings(sessionId) }
                } catch (e: ServiceException) {
                    onLoadFailed(e.failure)
                    return@launch
                }
            val overtaken = generation != opened || entry.revision != revision
            if (overtaken || entry.state == RequestSettingsState.Forgotten) return@launch
            if (entry.state !is RequestSettingsState.Failed) {
                entry.state = RequestSettingsState.Stored(loaded)
            }
            if (activeKey == sessionId) {
                current = entry.settings
            }
        }
    }

    /** Updates [sessionId] optimistically to [next] and serializes saving it to the engine. */
    fun change(sessionId: String?, next: SessionSettings) {
        val entry = entryOf(sessionId)
        if (entry.state == RequestSettingsState.Forgotten) return
        val stored = (entry.state as? RequestSettingsState.Stored)?.settings
        if (stored != null && sessionSettingsEqual(stored, next)) {
            if (activeKey == sessionId) current = next
            return
        }
        val revision = entry.revise()
        if (activeKey == sessionId) current = next
        save(sessionId, entry, next, revision)
    }

    /**
     * Clears the new-session (`null`) settings once a session adopted [snapshot], unless the user
     * changed the new-session settings meanwhile; returns whether they were unchanged.
     */
    fun clearNewSessionIfUnchanged(
        snapshot: SessionSettings,
        isNewSessionActive: Boolean,
    ): Boolean {
        val stored = settingsOf(null)
        if (!sessionSettingsEqual(stored, snapshot)) return false
        if (isEmptySessionSettings(stored)) return true
        if (isNewSessionActive) {
            change(null, EMPTY_SESSION_SETTINGS)
        } else {
            val entry = entryOf(null)
            save(null, entry, EMPTY_SESSION_SETTINGS, entry.revise())
        }
        return true
    }

    /** Marks [sessionId] deleted so later changes and settled writes are ignored. */
    fun forget(sessionId: String) {
        val entry = entryOf(sessionId)
        entry.state = RequestSettingsState.Forgotten
        if (activeKey == sessionId) {
            current = EMPTY_SESSION_SETTINGS
        }
    }

    /** Suspends until queued reads and saves for [sessionId] have completed. */
    suspend fun awaitQueued(sessionId: String) {
        entries[sessionId]?.queue?.withLock {}
    }

    private fun entryOf(sessionId: String?): SessionRequestEntry =
        entries.getOrPut(sessionId) { SessionRequestEntry() }

    private fun save(
        sessionId: String?,
        entry: SessionRequestEntry,
        settings: SessionSettings,
        revision: Long,
    ) {
        entry.state = RequestSettingsState.Saving(settings, entry.isFailing)
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            withContext(NonCancellable) {
                entry.queue.withLock {
                    if (entry.state == RequestSettingsState.Forgotten) return@withLock
                    val failure =
                        try {
                            api.setSessionSettings(sessionId, settings)
                            null
                        } catch (e: ServiceException) {
                            e.failure
                        }
                    if (entry.state == RequestSettingsState.Forgotten) return@withLock
                    settle(entry, settings, isLatest = entry.revision == revision, failure)
                }
            }
        }
    }

    private fun settle(
        entry: SessionRequestEntry,
        settings: SessionSettings,
        isLatest: Boolean,
        failure: ClientFailure?,
    ) {
        if (failure == null) {
            if (isLatest) {
                entry.state = RequestSettingsState.Stored(settings)
            } else {
                entry.passOutcome(false)
            }
            return
        }
        if (failure.isControlledElsewhere) {
            if (isLatest) entry.state = RequestSettingsState.Unknown
            return
        }
        if (!entry.isFailing) onSaveFailed(failure)
        if (isLatest) {
            entry.state = RequestSettingsState.Failed(settings)
        } else {
            entry.passOutcome(true)
        }
    }
}

private val ClientFailure.isControlledElsewhere: Boolean
    get() = this is ClientFailure.Answered && v1.reason == FailureReason.SessionControlledElsewhere
