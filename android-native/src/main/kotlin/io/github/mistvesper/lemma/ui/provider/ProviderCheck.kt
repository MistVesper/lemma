package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.core.ProviderEndpoint
import io.github.mistvesper.lemma.i18n.failureNotice
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

private sealed interface CheckState {
    data object Idle : CheckState

    data class Preparing(val attemptId: Long) : CheckState

    data class Checking(val attemptId: Long, val key: String) : CheckState

    data class Finished(val key: String, val outcome: CheckResult) : CheckState
}

/**
 * Connectivity check of the open endpoint of a provider, whose result shows only while [checkKey]
 * and the model are the checked ones. [prepare] saves pending edits first and returns whether the
 * engine stored them.
 */
internal class ProviderCheck(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val endpoint: () -> ProviderEndpoint,
    private val pickedModel: () -> String?,
    private val prepare: suspend () -> Boolean,
    private val checkKey: () -> String,
) {
    private var nextAttempt = 0L
    private var state by mutableStateOf<CheckState>(CheckState.Idle)

    val model: String?
        get() {
            val available = endpoint().models
            return pickedModel()?.takeIf { picked -> available.any { it.id == picked } }
                ?: available.firstOrNull()?.id
        }

    val result: CheckResult?
        get() =
            when (val current = state) {
                CheckState.Idle -> null
                is CheckState.Preparing -> CheckResult.Checking
                is CheckState.Checking ->
                    CheckResult.Checking.takeIf { current.key == fullKey(model) }
                is CheckState.Finished -> current.outcome.takeIf { current.key == fullKey(model) }
            }

    fun run() {
        if (state is CheckState.Preparing || model == null) return
        val attempt = CheckState.Preparing(++nextAttempt)
        state = attempt
        scope.launch {
            val ready = prepare()
            if (state != attempt) return@launch
            val targetModel = model
            if (ready && targetModel != null) check(attempt.attemptId, targetModel)
            else state = CheckState.Idle
        }
    }

    /** Drops the result and gives up a check that is preparing or running. */
    fun clear() {
        state = CheckState.Idle
    }

    private suspend fun check(attemptId: Long, targetModel: String) {
        val running = CheckState.Checking(attemptId, fullKey(targetModel))
        state = running
        val outcome =
            try {
                api.checkProvider(endpoint().id, targetModel)
                CheckResult.Passed
            } catch (e: ServiceException) {
                CheckResult.Failed(failureNotice(e.failure))
            }
        if (state == running) state = CheckState.Finished(running.key, outcome)
    }

    private fun fullKey(model: String?): String = "${checkKey()}\n$model"
}
