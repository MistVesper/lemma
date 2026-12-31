package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.surface.SurfacePhase
import io.github.mistvesper.lemma.surface.TreeRowKind
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaSnackbarHost
import io.github.mistvesper.lemma.ui.components.LoadFailure
import io.github.mistvesper.lemma.ui.components.shortLabel

/**
 * The open session under its top bar: its turns, the state of its run, the composer, and one
 * mutually exclusive [SessionSheet] at a time. [onOpenEndpoint] receives the ID of an endpoint
 * whose settings to open, and [onManageProviders] opens the provider list instead once it is gone.
 */
@Composable
internal fun SessionStage(
    viewModel: AgentViewModel,
    sessionTitle: String?,
    createSession: suspend (directories: List<String>, settings: SessionSettings?) -> Session,
    onOpenDrawer: () -> Unit,
    onManageProviders: () -> Unit,
    onOpenEndpoint: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val composerFocus = remember { FocusRequester() }
    val snackbar = remember { SnackbarHostState() }
    var sheet by
        rememberSaveable(stateSaver = SessionSheetSaver) {
            mutableStateOf<SessionSheet>(SessionSheet.None)
        }
    val closeSheet = { sheet = SessionSheet.None }
    val openModelPicker = { sheet = SessionSheet.ModelPicker }
    val openTree = { sheet = SessionSheet.Tree }
    val session = viewModel.openSession
    val status = session?.status
    val directories = viewModel.directories
    val providers = viewModel.providers
    val providersState = viewModel.providersState
    val offersModel = providersState.offersModel
    val selection = viewModel.selection
    SideEffect(Unit) { viewModel.loadProviders() }
    FailureSnackbar(viewModel.error, snackbar, viewModel::dismissError)

    Column(
        modifier = modifier.fillMaxSize().background(LemmaTheme.colors.canvas).safeDrawingPadding()
    ) {
        SessionTopBar(
            title = stageTitle(isOpen = session != null, sessionTitle = sessionTitle),
            onOpenDrawer = onOpenDrawer,
            onOpenTree = openTree.takeIf { session != null },
            onNewSession = viewModel::newSession.takeIf { session != null },
        )
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            when (val phase = status?.phase) {
                SurfacePhase.Loading -> Unit
                is SurfacePhase.LoadFailed ->
                    LoadFailure(
                        notice = failureNotice(phase.v1),
                        onRetry = viewModel::reload,
                        modifier = Modifier.padding(16.dp),
                    )
                SurfacePhase.Ready,
                null ->
                    key(session?.id) {
                        MessageList(
                            turns = session?.turns.orEmpty(),
                            providers = providers,
                            canRegenerate = viewModel.canEditSession,
                            onRegenerate = viewModel::regenerate,
                            onOpenStep = { sheet = SessionSheet.Step(it) },
                            onOpenCode = { messageId, blockIndex ->
                                sheet = SessionSheet.Code(messageId, blockIndex)
                            },
                            modifier = Modifier.fillMaxSize(),
                        )
                    }
            }
            if (sheet != SessionSheet.Directories) {
                LemmaSnackbarHost(
                    snackbar = snackbar,
                    contentColor = LemmaTheme.colors.danger,
                    modifier = Modifier.align(Alignment.BottomCenter),
                )
            }
        }
        if (status?.run?.reconnecting == true) {
            Text(
                text = stringResource(R.string.agent_reconnecting),
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.warning,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
            )
        }
        MessageComposer(
            value = viewModel.input,
            onValueChange = viewModel::changeInput,
            control = viewModel.control,
            onTakeControl = viewModel::takeControl,
            turnRunning = viewModel.turnRunning,
            hasModel = selection != null,
            onSend = { viewModel.send(createSession) },
            onSteer = viewModel::steer,
            onStop = viewModel::stop.takeIf { viewModel.stopsInComposer },
            modelLabel = if (offersModel == true) providers.nameOf(selection) else null,
            modelProtocolBadge = providers.protocolBadgeOf(selection),
            onOpenModelPicker = openModelPicker,
            onSetUpProvider = onManageProviders.takeIf { offersModel == false },
            focusRequester = composerFocus,
            enabled = viewModel.takesText,
        ) {
            when (providersState) {
                ProvidersState.Loading,
                is ProvidersState.Ready -> Unit
                is ProvidersState.Failed ->
                    ProvidersFailedDock(providersState.notice, onRetry = viewModel::retryProviders)
            }
            status?.dock?.let {
                ComposerDock(
                    dock = it,
                    model = selection?.model,
                    canSwitchModel = offersModel != null,
                    onRestore = viewModel::cancelRewind,
                    onRetry = viewModel::regenerate,
                    onSwitchModel = openModelPicker,
                    onOpenEndpoint = { endpointId ->
                        providers.openEndpoint(endpointId, onOpenEndpoint, onManageProviders)
                    },
                    onNewSession = viewModel::newSession,
                )
            }
            status?.run?.let {
                RunningStatusRow(
                    run = it,
                    onStop = viewModel::stop.takeUnless { viewModel.stopsInComposer },
                )
            }
            SessionInfoRow(
                directories = directories.bound,
                status = status,
                contextWindow = viewModel.contextWindow,
                onOpenDirectories = { sheet = SessionSheet.Directories },
                onOpenUsage = { sheet = SessionSheet.Usage },
            )
        }
    }

    when (val activeSheet = sheet) {
        SessionSheet.ModelPicker ->
            ModelPickerSheet(
                providers = providers,
                selection = selection,
                onSelect = { choice ->
                    viewModel.selectModel(choice)
                    closeSheet()
                },
                onManageProviders = {
                    closeSheet()
                    onManageProviders()
                },
                onDismiss = closeSheet,
            )
        is SessionSheet.Step ->
            session?.let { InspectedStep(it, activeSheet.stepId, onDismiss = closeSheet) }
        is SessionSheet.Code ->
            session?.let { OpenedCode(it.turns, activeSheet, onDismiss = closeSheet) }
        SessionSheet.Tree ->
            session?.let {
                OpenedTree(
                    session = it,
                    navigable = viewModel.canEditSession,
                    labelable = viewModel.takesLabels,
                    onSelect = { row ->
                        closeSheet()
                        if (row.kind == TreeRowKind.QUESTION) {
                            viewModel.rewind(row.id)
                            composerFocus.requestFocus()
                        } else {
                            viewModel.switchLeaf(row.id)
                        }
                    },
                    onSaveLabel = viewModel::labelMessage,
                    onDismiss = closeSheet,
                )
            }
        SessionSheet.Usage ->
            status?.let { UsageSheet(it, viewModel.contextWindow, onDismiss = closeSheet) }
        SessionSheet.Directories ->
            DirectorySheet(
                directories = directories,
                enabled = viewModel.canEditSession,
                snackbar = snackbar,
                onDismiss = closeSheet,
            )
        SessionSheet.None -> Unit
    }
}

/** Opens the endpoint [endpointId], or the provider list when it is absent or deleted. */
private fun List<Provider>.openEndpoint(
    endpointId: String?,
    onOpenEndpoint: (String) -> Unit,
    onManageProviders: () -> Unit,
) {
    if (endpointId != null && any { it.hasEndpoint(endpointId) }) {
        onOpenEndpoint(endpointId)
    } else {
        onManageProviders()
    }
}

/** The display name of the model [choice] names, or the request to select one. */
@Composable
@ReadOnlyComposable
private fun List<Provider>.nameOf(choice: ModelChoice?): String =
    choice?.let { modelOf(it)?.name ?: it.model } ?: stringResource(R.string.session_select_model)

@Composable
@ReadOnlyComposable
private fun List<Provider>.protocolBadgeOf(choice: ModelChoice?): String? =
    choice?.let { distinguishingFormat(it) }?.shortLabel()

/** Whether the composer takes text: the open session is loaded, or the next one starts with it. */
private val AgentViewModel.takesText: Boolean
    get() {
        val phase = openSession?.status?.phase
        return phase == null || phase == SurfacePhase.Ready
    }

private val AgentViewModel.takesLabels: Boolean
    get() = openSession?.status?.phase == SurfacePhase.Ready && control == ComposerControl.ACTIVE

/**
 * Whether the button of the composer stops the running turn: there is no text to send, or the text
 * already waits for its session to be created.
 */
private val AgentViewModel.stopsInComposer: Boolean
    get() =
        turnRunning &&
            control == ComposerControl.ACTIVE &&
            (stage is StageState.Creating || input.isBlank())

/** The title of the open session, or the app name while none [isOpen]. */
@Composable
@ReadOnlyComposable
private fun stageTitle(isOpen: Boolean, sessionTitle: String?): String =
    when {
        !isOpen -> stringResource(R.string.common_app_name)
        sessionTitle.isNullOrBlank() -> stringResource(R.string.sidebar_new_session)
        else -> sessionTitle
    }
