package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.core.UpdateProviderEndpointRequest

/**
 * A request that keeps every field of the endpoint [endpointId]; a copy of it names the fields to
 * change.
 */
internal fun emptyUpdate(endpointId: String): UpdateProviderEndpointRequest =
    UpdateProviderEndpointRequest(
        endpointId = endpointId,
        baseUrl = null,
        apiKey = null,
        enabled = null,
        apiPath = null,
        models = null,
    )
