package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.surface.SurfacePhase
import io.github.mistvesper.lemma.surface.TreeRowKind
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaButton
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.agent_reconnecting
import lemma.mobile.shared.generated.resources.common_app_name
import lemma.mobile.shared.generated.resources.common_retry
import lemma.mobile.shared.generated.resources.session_select_model
import lemma.mobile.shared.generated.resources.sidebar_new_session
import org.jetbrains.compose.resources.stringResource

/**
 * The open session under its top bar: its turns, the state of its run, the composer, and one
 * mutually exclusive [SessionSheet] at a time.
 */
@Composable
internal fun SessionStage(
    viewModel: AgentViewModel,
    sessionTitle: String?,
    createSession: suspend (directories: List<String>) -> Session,
    onOpenDrawer: () -> Unit,
    onManageProviders: () -> Unit,
    onOpenProvider: (String) -> Unit,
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
    SideEffect(Unit) { viewModel.loadProviders() }
    FailureSnackbar(viewModel.error, snackbar, viewModel::dismissError)

    Column(modifier = modifier.fillMaxSize().background(LemmaTheme.colors.background)) {
        SessionTopBar(
            title = stageTitle(isOpen = session != null, sessionTitle = sessionTitle),
            onOpenDrawer = onOpenDrawer,
            onOpenTree = openTree.takeIf { session != null },
        )
        Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(LemmaTheme.colors.border))
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            when (val phase = status?.phase) {
                SurfacePhase.Loading -> Unit
                is SurfacePhase.LoadFailed ->
                    LoadFailure(failureNotice(phase.v1), onRetry = viewModel::reload)
                SurfacePhase.Ready,
                null ->
                    key(session?.id) {
                        MessageList(
                            turns = session?.turns.orEmpty(),
                            providers = viewModel.providers,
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
                FailureSnackbarHost(snackbar, Modifier.align(Alignment.BottomCenter))
            }
        }
        if (status?.run?.reconnecting == true) {
            Text(
                text = stringResource(Res.string.agent_reconnecting),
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
            hasModel = viewModel.selection != null,
            onSend = { viewModel.send(createSession) },
            onSteer = viewModel::steer,
            modelLabel =
                if (viewModel.providers.any { it.enabled }) {
                    viewModel.selection?.model ?: stringResource(Res.string.session_select_model)
                } else {
                    null
                },
            onOpenModelPicker = openModelPicker,
            focusRequester = composerFocus,
        ) {
            status?.dock?.let {
                ComposerDock(
                    dock = it,
                    model = viewModel.selection?.model,
                    onRestore = viewModel::cancelRewind,
                    onRetry = viewModel::regenerate,
                    onSwitchModel = openModelPicker,
                    onOpenProvider = onOpenProvider,
                    onNewSession = viewModel::newSession,
                )
            }
            status?.run?.let { RunningStatusRow(run = it, onStop = viewModel::stop) }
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
                providers = viewModel.providers,
                selection = viewModel.selection,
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
                    labelable = viewModel.control == ComposerControl.ACTIVE,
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

/** The title of the open session, or the app name while none [isOpen]. */
@Composable
private fun stageTitle(isOpen: Boolean, sessionTitle: String?): String =
    when {
        !isOpen -> stringResource(Res.string.common_app_name)
        sessionTitle.isNullOrBlank() -> stringResource(Res.string.sidebar_new_session)
        else -> sessionTitle
    }

/** Why the messages could not be loaded, with a button that tries again. */
@Composable
private fun LoadFailure(notice: FailureNotice, onRetry: () -> Unit) {
    Box(modifier = Modifier.fillMaxSize().padding(16.dp), contentAlignment = Alignment.Center) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            FailureNoticeText(notice)
            LemmaButton(text = stringResource(Res.string.common_retry), onClick = onRetry)
        }
    }
}
