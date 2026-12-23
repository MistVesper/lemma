package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.data.ModelSelection

/** Whether an enabled provider in [providers] offers this model. */
internal fun ModelSelection.isOffered(providers: List<Provider>): Boolean = providers.any {
    it.id == providerId && it.enabled && it.models.any { offered -> offered.id == model }
}

/** [stored] when it is still offered, else the first model of the first enabled provider. */
internal fun defaultSelection(
    providers: List<Provider>,
    stored: ModelSelection?,
): ModelSelection? =
    stored?.takeIf { it.isOffered(providers) }
        ?: providers
            .firstOrNull { it.enabled && it.models.isNotEmpty() }
            ?.let { ModelSelection(it.id, it.models.first().id) }

/** The model of the newest assistant message in [newestFirst], when it is still offered. */
internal fun lastUsedSelection(
    newestFirst: List<Message>,
    providers: List<Provider>,
): ModelSelection? {
    val reply =
        newestFirst.firstOrNull {
            it.role == MessageRole.ASSISTANT && !it.model.isNullOrEmpty()
        } ?: return null
    val providerId = reply.providerId?.takeIf { it.isNotEmpty() } ?: return null
    val model = reply.model?.takeIf { it.isNotEmpty() } ?: return null
    return ModelSelection(providerId, model).takeIf { it.isOffered(providers) }
}
