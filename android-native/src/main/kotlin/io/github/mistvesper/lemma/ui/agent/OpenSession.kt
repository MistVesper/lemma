package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.Request
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.surface.CallEffect
import io.github.mistvesper.lemma.surface.CallReply
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.surface.DetailPatch
import io.github.mistvesper.lemma.surface.EditAvailability
import io.github.mistvesper.lemma.surface.EffectFailure
import io.github.mistvesper.lemma.surface.InputRejection
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.surface.StepDetail
import io.github.mistvesper.lemma.surface.SurfaceEffect
import io.github.mistvesper.lemma.surface.SurfaceInput
import io.github.mistvesper.lemma.surface.SurfaceOutput
import io.github.mistvesper.lemma.surface.SurfacePhase
import io.github.mistvesper.lemma.surface.SurfaceStatus
import io.github.mistvesper.lemma.surface.TreeRow
import io.github.mistvesper.lemma.surface.TurnView
import io.github.mistvesper.lemma.surface.WatchBatch
import io.github.mistvesper.lemma.surface.WatchEffect
import io.github.mistvesper.lemma.uniffi.SessionSurface
import kotlin.time.Clock
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * The open session [id] over its [SessionSurface], which runs on [lane]: each input is applied,
 * shown, and followed by its effects before the next one. An update keeps the objects of the
 * [turns] it leaves alone, so a streamed frame recomposes only the turn it changes. The inputs wait
 * for [after], the closing of the same session opened before, so that loading takes control behind
 * the release of that one.
 */
internal class OpenSession(
    val id: String,
    private val api: LemmaApi,
    private val parent: CoroutineScope,
    private val lane: CoroutineDispatcher,
    private val host: SessionHost,
    private val after: Job?,
) {
    private val scope = CoroutineScope(parent.coroutineContext + Job(parent.coroutineContext[Job]))
    private val surface = SessionSurface(id)
    private val reducing = Mutex()
    private val rebinding = Mutex()

    /** The running watches by the ticket of their effect. */
    private val watches = mutableMapOf<Int, Job>()

    var turns by mutableStateOf(emptyList<TurnView>())
        private set

    var status by
        mutableStateOf(
            SurfaceStatus(
                phase = SurfacePhase.Loading,
                control = ComposerControl.ACTIVE,
                edit = EditAvailability.Blocked(InputRejection.NOT_LOADED),
                run = null,
                dock = null,
                pathCount = 0,
                treeRevision = 0,
                lastModel = null,
                contextTokens = null,
                totalUsage = null,
            )
        )
        private set

    /** The detail of the inspected step; null while none is inspected or known. */
    var detail by mutableStateOf<StepDetail?>(null)
        private set

    /** The directories the tools work in, as last reported. */
    var directories by mutableStateOf<BoundDirectories>(BoundDirectories.Unknown)

    /** Receives why the messages could not be loaded, after unsent text returned to [host]. */
    var onLoadFailed: (ClientFailure) -> Unit = {}

    /** The model of the latest reply on the active path. */
    val lastModel: ModelChoice? by derivedStateOf { status.lastModel }

    /** Applies [input] once the inputs before it are done. */
    fun apply(input: SurfaceInput) {
        scope.launch {
            after?.join()
            reduce(input, scope)
        }
    }

    /** Takes over [row], which the session list delivered for this session. */
    fun follow(row: Session) {
        directories = BoundDirectories.Known(row.directories)
        apply(SurfaceInput.Listed(row))
    }

    /**
     * Replaces the directories by [change] of them once the changes before it are done; refused
     * until the engine reported them.
     */
    fun changeDirectories(change: (List<String>) -> List<String>): DirectoryChangeResult {
        if (directories == BoundDirectories.Unknown) return DirectoryChangeResult.RejectedUnknown
        scope.launch { rebinding.withLock { rebind(change) } }
        return DirectoryChangeResult.Queued
    }

    private suspend fun rebind(change: (List<String>) -> List<String>) {
        when (val current = directories) {
            BoundDirectories.Unknown -> Unit
            is BoundDirectories.Known ->
                try {
                    val changed = api.setSessionDirectories(id, change(current.paths))
                    directories = BoundDirectories.Known(changed.directories)
                } catch (e: ServiceException) {
                    host.notify(e.failure)
                }
        }
    }

    /** The rows of the session tree, which change with [SurfaceStatus.treeRevision]. */
    suspend fun tree(): List<TreeRow> = scope.async(lane) { surface.tree() }.await()

    /**
     * Leaves the session: cancels its calls and watches, returns unsent text to [host], gives up
     * control, and frees the surface, even when [parent] is already cancelled. The returned job
     * ends with all of it.
     */
    fun close(): Job {
        scope.cancel()
        return parent.launch(start = CoroutineStart.UNDISPATCHED) {
            withContext(NonCancellable) { reduce(SurfaceInput.Close, this) }
            surface.close()
        }
    }

    /**
     * Applies [input] and launches its calls and watches in [effects]. An applied input is always
     * shown, because its effects can carry the only copy of a draft.
     */
    private suspend fun reduce(input: SurfaceInput, effects: CoroutineScope) = reducing.withLock {
        withContext(NonCancellable) {
            val output =
                withContext(lane) {
                    surface.apply(input, Clock.System.now().toEpochMilliseconds())
                }
            if (input is SurfaceInput.Inspect) detail = null
            val previous = status.phase
            show(output)
            output.effects.forEach { perform(it, effects) }
            val phase = output.status.phase
            if (phase is SurfacePhase.LoadFailed && phase != previous) onLoadFailed(phase.v1)
        }
    }

    private fun show(output: SurfaceOutput) {
        output.turns?.let { update -> turns = turns.take(update.keep) + update.tail }
        status = output.status
        if (output.status.control != ComposerControl.ACTIVE) host.dropUnsavedDraft(id)
        output.detail?.let { patch -> detail = detail.patched(patch) }
    }

    private fun perform(effect: SurfaceEffect, effects: CoroutineScope) {
        when (effect) {
            is SurfaceEffect.Call -> effects.launch { reduce(answer(effect.v1), effects) }
            is SurfaceEffect.Watch -> watches[effect.v1.ticket] = effects.launch {
                    watch(effect.v1, effects)
                }
            is SurfaceEffect.StopWatch -> watches.remove(effect.v1)?.cancel()
            is SurfaceEffect.RetryAfter ->
                effects.launch {
                    delay(effect.v1.delayMs)
                    reduce(SurfaceInput.RetryElapsed(effect.v1.ticket), effects)
                }
            is SurfaceEffect.ReplaceDraft -> host.replaceDraft(id, effect.v1)
            is SurfaceEffect.RestoreDraft -> host.restoreDraft(id, effect.v1)
            is SurfaceEffect.Notify -> host.notify(effect.v1)
        }
    }

    private suspend fun answer(call: CallEffect): SurfaceInput =
        try {
            if (call.request is Request.ReleaseControl) host.awaitSavedDraft(id)
            SurfaceInput.CallReplied(CallReply(call.ticket, api.call(call.request)))
        } catch (e: ServiceException) {
            SurfaceInput.CallFailed(EffectFailure(call.ticket, e.failure))
        }

    private suspend fun watch(watch: WatchEffect, effects: CoroutineScope) {
        val ended =
            try {
                api.watchSession(watch.request).collect { frame ->
                    reduce(SurfaceInput.FrameArrived(WatchBatch(watch.ticket, frame)), effects)
                }
                SurfaceInput.WatchEnded(watch.ticket)
            } catch (e: ServiceException) {
                SurfaceInput.WatchFailed(EffectFailure(watch.ticket, e.failure))
            }
        watches.remove(watch.ticket)
        reduce(ended, effects)
    }
}

/** This detail after [patch], which appends only to prose and output. */
private fun StepDetail?.patched(patch: DetailPatch): StepDetail? =
    when (patch) {
        is DetailPatch.Replace -> patch.v1
        is DetailPatch.Append ->
            when (this) {
                is StepDetail.Prose -> StepDetail.Prose(v1 + patch.v1)
                is StepDetail.Output -> StepDetail.Output(v1 + patch.v1)
                is StepDetail.Code,
                is StepDetail.Web,
                null -> this
            }
    }
