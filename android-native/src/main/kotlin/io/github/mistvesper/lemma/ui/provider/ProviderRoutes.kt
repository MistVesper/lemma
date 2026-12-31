package io.github.mistvesper.lemma.ui.provider

import kotlinx.serialization.Serializable

/** The AI provider pages, which share one [ProviderViewModel]. */
@Serializable internal data object ProviderGraph

@Serializable internal data object ProviderListRoute

@Serializable internal data class ProviderDetailRoute(val endpointId: String)

@Serializable internal data class ModelEditRoute(val endpointId: String, val modelId: String)

@Serializable internal data object NewProviderRoute
