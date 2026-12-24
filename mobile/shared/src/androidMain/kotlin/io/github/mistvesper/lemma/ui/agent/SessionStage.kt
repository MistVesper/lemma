package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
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
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.surface.SurfacePhase
import io.github.mistvesper.lemma.surface.TreeRowKind
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.plainTextClipEntry
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.agent_reconnecting
import lemma.mobile.shared.generated.resources.common_app_name
import lemma.mobile.shared.generated.resources.common_copy_details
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
    val session = viewModel.openSession
    val status = session?.status
    val usage = status?.let { usageSummary(it, viewModel.contextWindow) }
    SideEffect(Unit) { viewModel.loadProviders() }
    FailureSnackbar(viewModel.error, snackbar, viewModel::dismissError)

    Column(modifier = modifier.fillMaxSize().background(LemmaTheme.colors.background)) {
        SessionTopBar(
            title =
                if (session == null) {
                    stringResource(Res.string.common_app_name)
                } else {
                    sessionTitle?.takeIf { it.isNotBlank() }
                        ?: stringResource(Res.string.sidebar_new_session)
                },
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
                            canRegenerate = viewModel.canBranch,
                            onRegenerate = viewModel::regenerate,
                            onOpenStep = { sheet = SessionSheet.Step(it) },
                            onOpenCode = { messageId, blockIndex ->
                                sheet = SessionSheet.Code(messageId, blockIndex)
                            },
                            modifier = Modifier.fillMaxSize(),
                        )
                    }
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
            usage?.let {
                SessionInfoRow(usage = it, onOpenUsage = { sheet = SessionSheet.Usage })
            }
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
                    navigable = viewModel.canBranch,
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
        SessionSheet.None -> Unit
    }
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
