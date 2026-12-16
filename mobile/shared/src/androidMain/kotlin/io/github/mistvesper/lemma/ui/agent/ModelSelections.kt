package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.lemma.data.ModelSelection

/** Whether an enabled provider in [providers] offers this model. */
internal fun ModelSelection.isOffered(providers: List<Provider>): Boolean = providers.any {
    it.id == providerId && it.enabled && it.modelsList.any { offered -> offered.id == model }
}

/** [stored] when it is still offered, else the first model of the first enabled provider. */
internal fun defaultSelection(
    providers: List<Provider>,
    stored: ModelSelection?,
): ModelSelection? =
    stored?.takeIf { it.isOffered(providers) }
        ?: providers
            .firstOrNull { it.enabled && it.modelsList.isNotEmpty() }
            ?.let { ModelSelection(it.id, it.modelsList.first().id) }

/** The model of the newest assistant message in [newestFirst], when it is still offered. */
internal fun lastUsedSelection(
    newestFirst: List<Message>,
    providers: List<Provider>,
): ModelSelection? {
    val reply =
        newestFirst.firstOrNull {
            it.role == MessageRole.MESSAGE_ROLE_ASSISTANT && it.model.isNotEmpty()
        } ?: return null
    if (reply.providerId.isEmpty()) return null
    return ModelSelection(reply.providerId, reply.model).takeIf { it.isOffered(providers) }
}
