package io.github.mistvesper.lemma.ui.components

import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderEndpoint

/** The enabled [models], at least one, of an enabled [endpoint] of [provider]. */
internal class ModelOffer(
    val provider: Provider,
    val endpoint: ProviderEndpoint,
    val models: List<Model>,
)

/** The models the user can pick, by endpoint. */
internal fun List<Provider>.modelOffers(): List<ModelOffer> = flatMap { provider ->
    provider.endpoints
        .filter { it.enabled }
        .map { endpoint -> ModelOffer(provider, endpoint, endpoint.models.filter { it.enabled }) }
        .filter { it.models.isNotEmpty() }
}

/** The model [choice] names; null when no endpoint has it. */
internal fun List<Provider>.modelOf(choice: ModelChoice): Model? =
    endpointOf(choice)?.models?.find { it.id == choice.model }

/**
 * The API format that tells the model [choice] names apart, which it needs once several models the
 * user can pick share its name or its ID; null otherwise.
 */
internal fun List<Provider>.distinguishingFormat(choice: ModelChoice): ApiFormat? {
    val selected = modelOf(choice) ?: return null
    val sharing =
        modelOffers()
            .flatMap { it.models }
            .count { it.name == selected.name || it.id == selected.id }
    return if (sharing > 1) endpointOf(choice)?.apiFormat else null
}

/** The endpoint [choice] names; null when there is none. */
internal fun List<Provider>.endpointOf(choice: ModelChoice): ProviderEndpoint? = flatMap {
    it.endpoints
}
    .find { it.id == choice.endpointId }
