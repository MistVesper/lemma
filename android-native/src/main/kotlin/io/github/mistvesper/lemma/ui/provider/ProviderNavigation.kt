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
            ProviderDetailDestination(
                endpointId = entry.toRoute<ProviderDetailRoute>().endpointId,
                providers = sharedViewModel(navController, entry, api),
                api = api,
                onBack = { navController.navigateUp() },
                onOpenEndpoint = { endpointId ->
                    navController.navigate(ProviderDetailRoute(endpointId)) {
                        popUpTo<ProviderDetailRoute> { inclusive = true }
                    }
                },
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
                )
            }
        }
        ProviderListState.Loading -> ProviderLoadingScreen(onBack = onBack)
    }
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
