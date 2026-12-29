package io.github.mistvesper.lemma

import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavController
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import io.github.mistvesper.lemma.client.EngineOpener
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.agent.AgentViewModel
import io.github.mistvesper.lemma.ui.agent.SessionStage
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.environment.EnvironmentScreen
import io.github.mistvesper.lemma.ui.environment.EnvironmentViewModel
import io.github.mistvesper.lemma.ui.preferences.AppearanceScreen
import io.github.mistvesper.lemma.ui.provider.ProviderDetailRoute
import io.github.mistvesper.lemma.ui.provider.ProviderGraph
import io.github.mistvesper.lemma.ui.provider.providerGraph
import io.github.mistvesper.lemma.ui.session.SessionAgentActions
import io.github.mistvesper.lemma.ui.session.SessionListViewModel
import io.github.mistvesper.lemma.ui.session.SessionScreen
import io.github.mistvesper.lemma.ui.settings.SettingsScreen
import io.github.mistvesper.lemma.ui.webprovider.WebProviderScreen
import io.github.mistvesper.lemma.ui.webprovider.WebProviderViewModel
import kotlinx.coroutines.flow.first

/**
 * The app over one [settings] store and one [engineOpener] for the whole process; a back press with
 * no page left to return to calls [onBackAtRoot].
 */
@Composable
@Suppress("ViewModelInjection")
fun App(
    settings: SettingsRepository,
    engineOpener: EngineOpener,
    modifier: Modifier = Modifier,
    onBackAtRoot: () -> Unit = {},
) {
    val appViewModel = viewModel { AppViewModel(engineOpener) }
    val gate = appViewModel.state.route()
    val navController = rememberNavController()
    val startRoute = remember { gate }

    LaunchedEffect(gate) {
        val current = navController.currentBackStackEntryFlow.first()
        if (!current.destination.hasRoute(gate::class)) {
            navController.navigate(gate) { popUpTo(navController.graph.id) { inclusive = true } }
        }
    }

    val theme by settings.theme.collectAsState()
    val language by settings.language.collectAsState()
    val dark = theme.isDark(isSystemInDarkTheme())

    AppLocale(language.tag) {
        LemmaTheme(darkTheme = dark) {
            val motion = MaterialTheme.motionScheme
            NavHost(
                navController = navController,
                startDestination = startRoute,
                modifier = modifier.fillMaxSize().background(LemmaTheme.colors.canvas),
                enterTransition = { pageEnter(forward = true, motion) },
                exitTransition = { pageExit(forward = true, motion) },
                popEnterTransition = { pageEnter(forward = false, motion) },
                popExitTransition = { pageExit(forward = false, motion) },
                predictivePopEnterTransition = { seekablePopEnter() },
                predictivePopExitTransition = { seekablePopExit() },
            ) {
                appRoutes(navController, appViewModel, settings, onBackAtRoot)
            }
        }
    }
}

private fun NavGraphBuilder.appRoutes(
    navController: NavController,
    appViewModel: AppViewModel,
    settings: SettingsRepository,
    onBackAtRoot: () -> Unit,
) {
    composable<OpeningRoute> { LoadingIndicator() }
    composable<EngineFailedRoute> {
        val failed = appViewModel.state as? AppState.Failed ?: return@composable
        EngineFailedView(error = failed.error.text(), onRetry = appViewModel::retry)
    }
    composable<SessionRoute> {
        val ready = appViewModel.state as? AppState.Ready ?: return@composable
        val agent = viewModel { AgentViewModel(ready.api, settings, createSavedStateHandle()) }
        LifecycleEventEffect(Lifecycle.Event.ON_STOP) { agent.flushDrafts() }
        val sessions = viewModel { SessionListViewModel(ready.api, agent.asSessionActions()) }
        SessionScreen(
            sessions = sessions,
            openSessionId = agent.openSession?.id,
            onNewSession = agent::newSession,
            onOpenSettings = { navController.navigate(SettingsRoute) },
            onBackAtRoot = {
                if (navController.previousBackStackEntry == null) onBackAtRoot()
                else navController.popBackStack()
            },
        ) { openDrawer ->
            SessionStage(
                viewModel = agent,
                sessionTitle = sessions.currentSession?.title,
                createSession = sessions::createSession,
                onOpenDrawer = openDrawer,
                onManageProviders = { navController.navigate(ProviderGraph) },
                onOpenEndpoint = { endpointId ->
                    navController.navigate(ProviderDetailRoute(endpointId))
                },
            )
        }
    }
    settingsRoutes(navController, appViewModel, settings)
    providerGraph(navController, appViewModel::readyApi)
}

private fun NavGraphBuilder.settingsRoutes(
    navController: NavController,
    appViewModel: AppViewModel,
    settings: SettingsRepository,
) {
    composable<SettingsRoute> {
        val theme by settings.theme.collectAsState()
        SettingsScreen(
            theme = theme,
            onAppearance = { navController.navigate(AppearanceRoute) },
            onProviders = { navController.navigate(ProviderGraph) },
            onWebProviders = { navController.navigate(WebProviderRoute) },
            onEnvironment = { navController.navigate(EnvironmentRoute) },
            onBack = { navController.navigateUp() },
        )
    }
    composable<WebProviderRoute> {
        val ready = appViewModel.state as? AppState.Ready ?: return@composable
        WebProviderScreen(
            viewModel = viewModel { WebProviderViewModel(ready.api) },
            onBack = { navController.navigateUp() },
        )
    }
    composable<EnvironmentRoute> {
        val ready = appViewModel.state as? AppState.Ready ?: return@composable
        EnvironmentScreen(
            viewModel = viewModel { EnvironmentViewModel(ready.api) },
            onBack = { navController.navigateUp() },
        )
    }
    composable<AppearanceRoute> {
        AppearanceScreen(settings = settings, onBack = { navController.navigateUp() })
    }
}

private fun AgentViewModel.asSessionActions(): SessionAgentActions =
    object : SessionAgentActions {
        override fun openSessionId(): String? = openSession?.id

        override fun selectSession(session: Session) = this@asSessionActions.selectSession(session)

        override fun followListed(sessions: List<Session>) =
            this@asSessionActions.followListed(sessions)

        override fun closeSession(sessionId: String) = this@asSessionActions.closeSession(sessionId)

        override fun showError(notice: FailureNotice) = this@asSessionActions.showError(notice)
    }

private fun AppState.route(): Any =
    when (this) {
        AppState.Opening -> OpeningRoute
        is AppState.Failed -> EngineFailedRoute
        is AppState.Ready -> SessionRoute
    }

@Composable
private fun LoadingIndicator() {
    Box(
        modifier = Modifier.fillMaxSize().safeDrawingPadding(),
        contentAlignment = Alignment.Center,
    ) {
        CircularProgressIndicator(color = LemmaTheme.colors.brand)
    }
}

@Composable
private fun EngineFailedView(error: String, onRetry: () -> Unit) {
    Box(
        modifier = Modifier.fillMaxSize().safeDrawingPadding().padding(24.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(
                text = error,
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.danger,
                textAlign = TextAlign.Center,
            )
            LemmaButton(text = stringResource(R.string.common_retry), onClick = onRetry)
        }
    }
}
