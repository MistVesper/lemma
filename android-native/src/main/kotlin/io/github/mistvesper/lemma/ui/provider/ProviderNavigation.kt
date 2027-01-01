package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation
import androidx.navigation.toRoute
import io.github.mistvesper.lemma.client.LemmaApi

/**
 * Adds the AI provider pages under [ProviderGraph] over [api]. A detail page whose endpoint is
 * gone, such as one just removed or of a provider just deleted, returns to the page below it.
 */
internal fun NavGraphBuilder.providerGraph(navController: NavController, api: LemmaApi) {
    navigation<ProviderGraph>(startDestination = ProviderListRoute) {
        composable<ProviderListRoute> { entry ->
            ProviderListScreen(
                viewModel = sharedViewModel(navController, entry, api),
                onBack = { navController.navigateUp() },
                onOpen = { endpointId ->
                    navController.navigate(ProviderDetailRoute(endpointId))
                },
                onNew = { navController.navigate(NewProviderRoute) },
            )
        }
        composable<ProviderDetailRoute> { entry ->
            val endpointId = entry.toRoute<ProviderDetailRoute>().endpointId
            ProviderDetailDestination(
                endpointId = endpointId,
                providers = sharedViewModel(navController, entry, api),
                api = api,
                onBack = { navController.navigateUp() },
                onOpenEndpoint = { nextEndpointId ->
                    navController.navigate(ProviderDetailRoute(nextEndpointId)) {
                        popUpTo<ProviderDetailRoute> { inclusive = true }
                    }
                },
                onEditModel = { modelId ->
                    navController.navigate(ModelEditRoute(endpointId, modelId))
                },
            )
        }
        composable<ModelEditRoute> { entry ->
            val route = entry.toRoute<ModelEditRoute>()
            ModelEditDestination(
                endpointId = route.endpointId,
                modelId = route.modelId,
                providers = sharedViewModel(navController, entry, api),
                detailOwner = remember(entry) { navController.previousBackStackEntry },
                api = api,
                onBack = { navController.navigateUp() },
            )
        }
        composable<NewProviderRoute> { entry ->
            val providers = sharedViewModel(navController, entry, api)
            NewProviderScreen(
                viewModel = viewModel { NewProviderViewModel(api, providers::store) },
                onBack = { navController.navigateUp() },
                onOpenEndpoint = { endpointId ->
                    navController.navigate(ProviderDetailRoute(endpointId)) {
                        popUpTo<NewProviderRoute> { inclusive = true }
                    }
                },
            )
        }
    }
}

@Composable
private fun ProviderDetailDestination(
    endpointId: String,
    providers: ProviderViewModel,
    api: LemmaApi,
    onBack: () -> Unit,
    onOpenEndpoint: (String) -> Unit,
    onEditModel: (String) -> Unit,
) {
    when (val state = providers.state) {
        is ProviderListState.Error -> SideEffect(Unit) { onBack() }
        is ProviderListState.Ready -> {
            val provider =
                state.providers.find { provider ->
                    provider.endpoints.any { it.id == endpointId }
                }
            if (provider == null) {
                SideEffect(Unit) { onBack() }
            } else {
                ProviderDetailScreen(
                    viewModel =
                        viewModel {
                            ProviderDetailViewModel(
                                api,
                                provider,
                                endpointId,
                                providers::store,
                                providers::remove,
                            )
                        },
                    onBack = onBack,
                    onOpenEndpoint = onOpenEndpoint,
                    onEditModel = onEditModel,
                )
            }
        }
        ProviderListState.Loading -> ProviderLoadingScreen(onBack = onBack)
    }
}

@Composable
private fun ModelEditDestination(
    endpointId: String,
    modelId: String,
    providers: ProviderViewModel,
    detailOwner: NavBackStackEntry?,
    api: LemmaApi,
    onBack: () -> Unit,
) {
    when (val state = providers.state) {
        is ProviderListState.Error -> SideEffect(Unit) { onBack() }
        ProviderListState.Loading -> ProviderLoadingScreen(onBack = onBack)
        is ProviderListState.Ready -> {
            val target = findEditTarget(state, endpointId, modelId)
            if (target == null || detailOwner == null) {
                SideEffect(Unit) { onBack() }
            } else {
                val detailViewModel =
                    sharedDetailViewModel(
                        owner = detailOwner,
                        api = api,
                        provider = target.provider,
                        endpointId = endpointId,
                        providers = providers,
                    )
                ModelEditScreen(
                    model = target.model,
                    apiFormat = target.endpoint.apiFormat,
                    baseUrl = target.endpoint.baseUrl,
                    capabilityCatalog = state.capabilityCatalog,
                    paramCatalog = state.paramCatalog,
                    onSave = { updated ->
                        detailViewModel.updateModel(updated)
                        onBack()
                    },
                    onCancel = onBack,
                )
            }
        }
    }
}

private data class EditTarget(
    val provider: io.github.mistvesper.lemma.core.Provider,
    val endpoint: io.github.mistvesper.lemma.core.ProviderEndpoint,
    val model: io.github.mistvesper.lemma.core.Model,
)

private fun findEditTarget(
    state: ProviderListState.Ready,
    endpointId: String,
    modelId: String,
): EditTarget? {
    val provider = state.providers.find { item -> item.endpoints.any { it.id == endpointId } }
    val endpoint = provider?.endpoints?.find { it.id == endpointId }
    val model = endpoint?.models?.find { it.id == modelId }
    return if (provider != null && endpoint != null && model != null) {
        EditTarget(provider, endpoint, model)
    } else {
        null
    }
}

@Composable
private fun sharedDetailViewModel(
    owner: NavBackStackEntry,
    api: LemmaApi,
    provider: io.github.mistvesper.lemma.core.Provider,
    endpointId: String,
    providers: ProviderViewModel,
): ProviderDetailViewModel =
    viewModel(viewModelStoreOwner = owner) {
        ProviderDetailViewModel(
            api,
            provider,
            endpointId,
            providers::store,
            providers::remove,
        )
    }

@Composable
private fun sharedViewModel(
    navController: NavController,
    entry: NavBackStackEntry,
    api: LemmaApi,
): ProviderViewModel {
    val graphEntry = remember(entry) { navController.getBackStackEntry<ProviderGraph>() }
    return viewModel(viewModelStoreOwner = graphEntry) { ProviderViewModel(api) }
}
