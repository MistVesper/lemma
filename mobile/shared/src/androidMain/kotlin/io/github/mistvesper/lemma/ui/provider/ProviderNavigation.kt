package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation
import androidx.navigation.toRoute
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.isPredefined

/**
 * Adds the AI provider pages under [ProviderGraph] over [api]. A detail page whose provider is
 * gone, such as one just deleted, returns to the list.
 */
internal fun NavGraphBuilder.providerGraph(navController: NavController, api: () -> LemmaApi?) {
    navigation<ProviderGraph>(startDestination = ProviderListRoute) {
        composable<ProviderListRoute> { entry ->
            val lemmaApi = api() ?: return@composable
            ProviderListScreen(
                viewModel = sharedViewModel(navController, entry, lemmaApi),
                onBack = { navController.navigateUp() },
                onOpen = { id -> navController.navigate(ProviderDetailRoute(id)) },
                onNew = { navController.navigate(NewProviderRoute) },
            )
        }
        composable<ProviderDetailRoute> { entry ->
            val lemmaApi = api() ?: return@composable
            ProviderDetailDestination(
                id = entry.toRoute<ProviderDetailRoute>().id,
                providers = sharedViewModel(navController, entry, lemmaApi),
                api = lemmaApi,
                onBack = { navController.navigateUp() },
            )
        }
        composable<NewProviderRoute> { entry ->
            val lemmaApi = api() ?: return@composable
            val providers = sharedViewModel(navController, entry, lemmaApi)
            NewProviderScreen(
                viewModel = viewModel { NewProviderViewModel(lemmaApi, providers::store) },
                onBack = { navController.navigateUp() },
                onOpenProvider = { id ->
                    navController.navigate(ProviderDetailRoute(id)) {
                        popUpTo<NewProviderRoute> { inclusive = true }
                    }
                },
            )
        }
    }
}

@Composable
private fun ProviderDetailDestination(
    id: String,
    providers: ProviderViewModel,
    api: LemmaApi,
    onBack: () -> Unit,
) {
    when (val state = providers.state) {
        is ProviderListState.Error -> {
            val currentOnBack by rememberUpdatedState(onBack)
            LaunchedEffect(Unit) { currentOnBack() }
        }
        is ProviderListState.Ready -> {
            val provider = state.providers.find { it.id == id }
            when {
                provider == null -> {
                    val currentOnBack by rememberUpdatedState(onBack)
                    LaunchedEffect(Unit) { currentOnBack() }
                }
                provider.isPredefined ->
                    PredefinedProviderDetailScreen(
                        viewModel =
                            viewModel {
                                PredefinedProviderDetailViewModel(api, provider, providers::store)
                            },
                        onBack = onBack,
                    )
                else ->
                    ProviderDetailScreen(
                        viewModel =
                            viewModel {
                                ProviderDetailViewModel(
                                    api,
                                    provider,
                                    state.modelTemplate(provider.apiFormat),
                                    providers::store,
                                    providers::remove,
                                )
                            },
                        onBack = onBack,
                    )
            }
        }
        else -> ProviderLoadingScreen(onBack = onBack)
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
