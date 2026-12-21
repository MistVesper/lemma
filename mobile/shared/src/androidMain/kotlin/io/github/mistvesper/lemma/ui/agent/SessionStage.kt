package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.unit.dp
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.plainTextClipEntry
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.agent_reconnecting
import lemma.mobile.shared.generated.resources.common_app_name
import lemma.mobile.shared.generated.resources.common_copy_details
import lemma.mobile.shared.generated.resources.session_open_provider_settings
import lemma.mobile.shared.generated.resources.session_retry_with_model
import lemma.mobile.shared.generated.resources.session_rewind_banner
import lemma.mobile.shared.generated.resources.session_rewind_restore
import lemma.mobile.shared.generated.resources.session_select_model
import lemma.mobile.shared.generated.resources.session_switch_model_retry
import lemma.mobile.shared.generated.resources.sidebar_new_session
import org.jetbrains.compose.resources.stringResource

/**
 * The open session stage under its top bar, rendering immutable [AgentViewModel.entries], stream
 * status, composer, and one mutually exclusive [SessionSheet] at a time.
 */
@Composable
internal fun SessionStage(
    viewModel: AgentViewModel,
    sessionTitle: String?,
    createSession: suspend () -> Session,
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
    SideEffect(Unit) { viewModel.loadProviders() }
    FailureSnackbar(viewModel.error, snackbar, viewModel::dismissError)

    Column(modifier = modifier.fillMaxSize().background(LemmaTheme.colors.background)) {
        SessionTopBar(
            title =
                if (viewModel.openSession == null) {
                    stringResource(Res.string.common_app_name)
                } else {
                    sessionTitle?.takeIf { it.isNotBlank() }
                        ?: stringResource(Res.string.sidebar_new_session)
                },
            onOpenDrawer = onOpenDrawer,
            onOpenTree = openTree.takeIf { viewModel.openSession != null },
        )
        Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(LemmaTheme.colors.border))
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            key(viewModel.openSession?.id) {
                MessageList(
                    entries = viewModel.entries,
                    providers = viewModel.providers,
                    canRegenerate = !viewModel.turnRunning,
                    onRegenerate = viewModel::regenerate,
                    onOpenStep = { step -> sheet = SessionSheet.Step(step.id) },
                    onOpenCode = { messageId, blockIndex ->
                        sheet = SessionSheet.Code(messageId, blockIndex)
                    },
                    modifier = Modifier.fillMaxSize(),
                )
            }
            SnackbarHost(hostState = snackbar, modifier = Modifier.align(Alignment.BottomCenter)) {
                Snackbar(
                    snackbarData = it,
                    shape = LemmaTheme.shapes.md,
                    containerColor = LemmaTheme.colors.surface,
                    contentColor = LemmaTheme.colors.destructive,
                )
            }
        }
        if (viewModel.live?.reconnecting == true) {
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
            turnRunning = viewModel.turnRunning,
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
            ComposerNotice(
                rewinding = viewModel.rewinding,
                failure = viewModel.turnFailure,
                model = viewModel.selection?.model,
                onRestore = viewModel::cancelRewind,
                onSwitchModel = openModelPicker,
                onRetry = viewModel::retry,
                onOpenProvider = onOpenProvider,
                onNewSession = viewModel::newSession,
            )
            viewModel.live?.let { live ->
                RunningStatusRow(
                    step = runningStep(viewModel.liveSteps, live.reconnecting).text(),
                    startedAt = viewModel.turnStartedAt,
                    queuedCount = live.queued.size,
                    warn = live.reconnecting,
                    onStop = viewModel::stop,
                )
            }
        }
    }

    when (val activeSheet = sheet) {
        SessionSheet.ModelPicker ->
            ModelPickerSheet(
                providers = viewModel.providers,
                selection = viewModel.selection,
                onSelect = { selection ->
                    viewModel.selectModel(selection)
                    closeSheet()
                },
                onManageProviders = {
                    closeSheet()
                    onManageProviders()
                },
                onDismiss = closeSheet,
            )
        is SessionSheet.Step -> {
            val entries = viewModel.entries
            val step =
                remember(entries, activeSheet.stepId) { entries.findStep(activeSheet.stepId) }
            step?.let { StepDetailSheet(step = it, onDismiss = closeSheet) }
        }
        is SessionSheet.Code -> {
            val messages = viewModel.path
            val resolved =
                remember(messages, activeSheet.messageId, activeSheet.blockIndex) {
                    findCodeBlock(messages, activeSheet.messageId, activeSheet.blockIndex)
                }
            resolved?.let { CodeSheet(it.code, it.language, onDismiss = closeSheet) }
        }
        SessionSheet.Tree -> {
            val tree by remember { derivedStateOf { viewModel.buildSessionTree() } }
            tree?.let {
                SessionTreeSheet(
                    tree = it,
                    navigable = !viewModel.turnRunning,
                    onSelect = { row ->
                        closeSheet()
                        viewModel.openTreeRow(row, composerFocus)
                    },
                    onSaveLabel = viewModel::labelMessage,
                    onDismiss = closeSheet,
                )
            }
        }
        else -> Unit
    }
}

/**
 * Shows [notice] in [snackbar] and calls [onDismiss] once the snackbar closes; a failure that
 * carries a detail offers to copy that detail.
 */
@Composable
private fun FailureSnackbar(
    notice: FailureNotice?,
    snackbar: SnackbarHostState,
    onDismiss: () -> Unit,
) {
    val shown = notice?.let { it to it.text.text() }
    val clipboard = LocalClipboard.current
    val copyLabel = stringResource(Res.string.common_copy_details)
    val dismiss by rememberUpdatedState(onDismiss)
    LaunchedEffect(shown) {
        val current = shown ?: return@LaunchedEffect
        val action = if (current.first.detail.isEmpty()) null else copyLabel
        val result =
            snackbar.showSnackbar(
                current.second,
                actionLabel = action,
                duration = SnackbarDuration.Short,
            )
        if (result == SnackbarResult.ActionPerformed) {
            clipboard.setClipEntry(plainTextClipEntry(current.first.detail))
        }
        dismiss()
    }
}

@Composable
private fun ComposerNotice(
    rewinding: Boolean,
    failure: TurnFailure?,
    model: String?,
    onRestore: () -> Unit,
    onSwitchModel: () -> Unit,
    onRetry: () -> Unit,
    onOpenProvider: (String) -> Unit,
    onNewSession: () -> Unit,
) {
    if (rewinding) {
        ComposerDock(
            message = stringResource(Res.string.session_rewind_banner),
            color = LemmaTheme.colors.mutedForeground,
        ) {
            ComposerAction(
                text = stringResource(Res.string.session_rewind_restore),
                primary = false,
                onClick = onRestore,
            )
        }
        return
    }
    if (failure == null) return
    val actions = failureActions(failure.failure)
    if (actions.isEmpty()) return
    ComposerDock(message = null) {
        actions.forEachIndexed { index, action ->
            ComposerAction(
                text = action.label(failure, model),
                primary = index == 0,
                onClick = {
                    when (action) {
                        FailureAction.Retry -> onRetry()
                        FailureAction.SwitchModel -> onSwitchModel()
                        FailureAction.OpenProviderSettings -> onOpenProvider(failure.providerId)
                        FailureAction.NewSession -> onNewSession()
                    }
                },
            )
        }
    }
}

@Composable
private fun FailureAction.label(failure: TurnFailure, model: String?): String =
    when (this) {
        FailureAction.Retry ->
            stringResource(Res.string.session_retry_with_model, model ?: failure.model)
        FailureAction.SwitchModel -> stringResource(Res.string.session_switch_model_retry)
        FailureAction.OpenProviderSettings ->
            stringResource(Res.string.session_open_provider_settings)
        FailureAction.NewSession -> stringResource(Res.string.sidebar_new_session)
    }

private fun AgentViewModel.openTreeRow(row: TreeRow, composerFocus: FocusRequester) {
    if (row.question) {
        rewind(row.id)
        composerFocus.requestFocus()
    } else {
        switchLeaf(row.id)
    }
}
