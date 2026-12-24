package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.core.UpdateProviderRequest

/** A request that keeps every field of provider [id]; a copy of it names the fields to change. */
internal fun emptyUpdate(id: String): UpdateProviderRequest =
    UpdateProviderRequest(
        id = id,
        apiFormat = null,
        name = null,
        baseUrl = null,
        apiKey = null,
        enabled = null,
        apiPath = null,
        modelsPath = null,
        models = null,
    )
