package io.github.mistvesper.lemma

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import io.github.mistvesper.lemma.client.EngineOpener
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.agent.AgentViewModel
import io.github.mistvesper.lemma.ui.agent.SessionStage
import io.github.mistvesper.lemma.ui.components.LoadFailure
import io.github.mistvesper.lemma.ui.environment.EnvironmentScreen
import io.github.mistvesper.lemma.ui.environment.EnvironmentViewModel
import io.github.mistvesper.lemma.ui.model.ModelsScreen
import io.github.mistvesper.lemma.ui.model.ModelsViewModel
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
    val theme by settings.theme.collectAsState()
    val language by settings.language.collectAsState()
    val dark = theme.isDark(isSystemInDarkTheme())

    AppLocale(language.tag) {
        LemmaTheme(darkTheme = dark) {
            val motion = MaterialTheme.motionScheme
            AnimatedContent(
                targetState = appViewModel.state,
                modifier = modifier.fillMaxSize().background(LemmaTheme.colors.canvas),
                transitionSpec = {
                    fadeIn(motion.fastEffectsSpec()) togetherWith fadeOut(motion.fastEffectsSpec())
                },
                label = "AppState",
                contentKey = { it::class.java.name },
            ) { appState ->
                when (appState) {
                    AppState.Opening -> LoadingIndicator()
                    is AppState.Failed ->
                        LoadFailure(
                            notice = appState.notice,
                            onRetry = appViewModel::retry,
                            modifier = Modifier.safeDrawingPadding().padding(24.dp),
                        )
                    is AppState.Ready -> AppPages(appState.api, settings, onBackAtRoot)
                }
            }
        }
    }
}

/** The pages over the opened engine [api], whose back stack outlives a recreated activity. */
@Composable
private fun AppPages(api: LemmaApi, settings: SettingsRepository, onBackAtRoot: () -> Unit) {
    val navController = rememberNavController()
    val motion = MaterialTheme.motionScheme
    NavHost(
        navController = navController,
        startDestination = SessionRoute,
        modifier = Modifier.fillMaxSize(),
        enterTransition = { pageEnter(forward = true, motion) },
        exitTransition = { pageExit(forward = true, motion) },
        popEnterTransition = { pageEnter(forward = false, motion) },
        popExitTransition = { pageExit(forward = false, motion) },
        predictivePopEnterTransition = { seekablePopEnter() },
        predictivePopExitTransition = { seekablePopExit() },
    ) {
        appRoutes(navController, api, settings, onBackAtRoot)
        settingsRoutes(navController, api, settings)
        providerGraph(navController, api)
    }
}

private fun NavGraphBuilder.appRoutes(
    navController: NavController,
    api: LemmaApi,
    settings: SettingsRepository,
    onBackAtRoot: () -> Unit,
) {
    composable<SessionRoute> {
        val agent = viewModel { AgentViewModel(api, settings, createSavedStateHandle()) }
        LifecycleEventEffect(Lifecycle.Event.ON_STOP) { agent.flushDrafts() }
        val sessions = viewModel { SessionListViewModel(api, agent.asSessionActions()) }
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
}

private fun NavGraphBuilder.settingsRoutes(
    navController: NavController,
    api: LemmaApi,
    settings: SettingsRepository,
) {
    composable<SettingsRoute> {
        val theme by settings.theme.collectAsState()
        SettingsScreen(
            theme = theme,
            onAppearance = { navController.navigate(AppearanceRoute) },
            onProviders = { navController.navigate(ProviderGraph) },
            onModels = { navController.navigate(ModelsRoute) },
            onWebProviders = { navController.navigate(WebProviderRoute) },
            onEnvironment = { navController.navigate(EnvironmentRoute) },
            onBack = { navController.navigateUp() },
        )
    }
    composable<ModelsRoute> {
        ModelsScreen(
            viewModel = viewModel { ModelsViewModel(api) },
            onManageProviders = { navController.navigate(ProviderGraph) },
            onBack = { navController.navigateUp() },
        )
    }
    composable<WebProviderRoute> {
        WebProviderScreen(
            viewModel = viewModel { WebProviderViewModel(api) },
            onBack = { navController.navigateUp() },
        )
    }
    composable<EnvironmentRoute> {
        EnvironmentScreen(
            viewModel = viewModel { EnvironmentViewModel(api) },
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

@Composable
private fun LoadingIndicator() {
    Box(
        modifier = Modifier.fillMaxSize().safeDrawingPadding(),
        contentAlignment = Alignment.Center,
    ) {
        CircularProgressIndicator(color = LemmaTheme.colors.brand)
    }
}
