package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.client.SUPPORTED_API_FORMATS
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderEndpoint

/** The API formats the user can still add to this provider; a built-in one takes none. */
internal val Provider.missingFormats: List<ApiFormat>
    get() =
        if (builtin) emptyList()
        else SUPPORTED_API_FORMATS.filter { format -> endpoints.none { it.apiFormat == format } }

/** This provider with [changed] in place of the endpoint with the same ID. */
internal fun Provider.withEndpoint(changed: ProviderEndpoint): Provider =
    copy(endpoints = endpoints.map { if (it.id == changed.id) changed else it })
