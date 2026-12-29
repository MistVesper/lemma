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

/**
 * Connectivity check state for the open endpoint of a provider, discarding stale results when
 * inputs or selection change. [prepare] saves pending edits first and returns whether the engine
 * stored them.
 */
internal class ProviderCheck(
    private val api: LemmaApi,
    private val scope: CoroutineScope,
    private val endpoint: () -> ProviderEndpoint,
    private val pickedModel: () -> String?,
    private val prepare: suspend () -> Boolean,
    private val checkKey: () -> String,
) {
    private var preparing by mutableStateOf(false)
    private var checked by mutableStateOf<Pair<String, CheckResult>?>(null)

    val model: String?
        get() {
            val available = endpoint().models
            return pickedModel()?.takeIf { picked -> available.any { it.id == picked } }
                ?: available.firstOrNull()?.id
        }

    val result: CheckResult?
        get() =
            if (preparing) CheckResult.Checking
            else checked?.takeIf { it.first == fullKey(model) }?.second

    fun run() {
        if (preparing || model == null) return
        preparing = true
        scope.launch {
            val ready = prepare()
            preparing = false
            model?.takeIf { ready }?.let { check(it) }
        }
    }

    private suspend fun check(targetModel: String) {
        val key = fullKey(targetModel)
        val pending = key to CheckResult.Checking
        checked = pending
        val outcome =
            try {
                api.checkProvider(endpoint().id, targetModel)
                CheckResult.Passed
            } catch (e: ServiceException) {
                CheckResult.Failed(failureNotice(e.failure))
            }
        if (checked == pending) checked = key to outcome
    }

    fun clear() {
        checked = null
    }

    private fun fullKey(model: String?): String = "${checkKey()}\n$model"
}
