package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderEndpoint

/** The format a provider page opens with: that of the first enabled endpoint, else the first. */
internal fun Provider.initialFormat(): ApiFormat =
    (endpoints.firstOrNull { it.enabled } ?: endpoints.first()).apiFormat

/** The endpoint for [apiFormat], which must be one the provider has. */
internal fun Provider.endpointFor(apiFormat: ApiFormat): ProviderEndpoint = endpoints.first {
    it.apiFormat == apiFormat
}

/** This provider with [changed] in place of the endpoint with the same ID. */
internal fun Provider.withEndpoint(changed: ProviderEndpoint): Provider =
    copy(endpoints = endpoints.map { if (it.id == changed.id) changed else it })
