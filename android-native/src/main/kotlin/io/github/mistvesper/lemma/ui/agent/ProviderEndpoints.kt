package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.Provider

/** Whether [endpointId] names an endpoint of this provider. */
internal fun Provider.hasEndpoint(endpointId: String?): Boolean = endpoints.any {
    it.id == endpointId
}

/** Whether the user can pick any model of this provider. */
internal val Provider.offersModel: Boolean
    get() = endpoints.any { endpoint -> endpoint.enabled && endpoint.models.any { it.enabled } }
