package io.github.mistvesper.lemma.ui.agent

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import io.github.mistvesper.lemma.core.ParamControl
import io.github.mistvesper.lemma.core.ParamState
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.surface.SurfaceInput
import io.github.mistvesper.lemma.surface.TreeRow
import io.github.mistvesper.lemma.surface.TreeRowKind
import io.github.mistvesper.lemma.surface.TurnView

/** Renders the single active [SessionSheet] of [SessionStage]. */
@Composable
internal fun ActiveSessionSheet(
    activeSheet: SessionSheet,
    session: OpenSession?,
    providers: List<Provider>,
    selection: ModelChoice?,
    pillControls: List<ParamControl>,
    paneControls: List<ParamControl>,
    directories: SessionDirectories,
    contextWindow: Long?,
    canEditSession: Boolean,
    takesLabels: Boolean,
    snackbar: SnackbarHostState,
    onParamChange: (String, ParamState) -> Unit,
    onSelectModel: (ModelChoice) -> Unit,
    onRewind: (String) -> Unit,
    onSwitchLeaf: (String) -> Unit,
    onSaveLabel: (String, String) -> Unit,
    onManageProviders: () -> Unit,
    onDismiss: () -> Unit,
) {
    when (activeSheet) {
        SessionSheet.ModelPicker ->
            ModelPickerSheet(
                providers = providers,
                selection = selection,
                pillParams = pillControls,
                onParamChange = onParamChange,
                onSelect = { choice ->
                    onSelectModel(choice)
                    onDismiss()
                },
                onManageProviders = {
                    onDismiss()
                    onManageProviders()
                },
                onDismiss = onDismiss,
            )
        SessionSheet.RequestParams ->
            RequestParamsSheet(
                params = paneControls,
                onChange = onParamChange,
                onDismiss = onDismiss,
            )
        is SessionSheet.Step ->
            session?.let { InspectedStep(it, activeSheet.stepId, onDismiss = onDismiss) }
        is SessionSheet.Code ->
            session?.let { OpenedCode(it.turns, activeSheet, onDismiss = onDismiss) }
        SessionSheet.Tree ->
            session?.let {
                OpenedTree(
                    session = it,
                    navigable = canEditSession,
                    labelable = takesLabels,
                    onSelect = { row ->
                        onDismiss()
                        if (row.kind == TreeRowKind.QUESTION) {
                            onRewind(row.id)
                        } else {
                            onSwitchLeaf(row.id)
                        }
                    },
                    onSaveLabel = onSaveLabel,
                    onDismiss = onDismiss,
                )
            }
        SessionSheet.Usage ->
            session?.status?.let { UsageSheet(it, contextWindow, onDismiss = onDismiss) }
        SessionSheet.Directories ->
            DirectorySheet(
                directories = directories,
                enabled = canEditSession,
                snackbar = snackbar,
                onDismiss = onDismiss,
            )
        SessionSheet.None -> Unit
    }
}

/**
 * The sheet of the step [stepId] of [session], which streams its detail while the sheet is open.
 */
@Composable
internal fun InspectedStep(session: OpenSession, stepId: String, onDismiss: () -> Unit) {
    DisposableEffect(session, stepId) {
        session.apply(SurfaceInput.Inspect(stepId))
        onDispose { session.apply(SurfaceInput.Inspect(null)) }
    }
    val step = session.turns.firstNotNullOfOrNull { turn -> turn.steps.find { it.id == stepId } }
    step?.let { StepDetailSheet(step = it, detail = session.detail, onDismiss = onDismiss) }
}

/**
 * The sheet of the code block [code] names in [turns]; the last text found stays while a running
 * turn moves on to its next reply.
 */
@Composable
internal fun OpenedCode(turns: List<TurnView>, code: SessionSheet.Code, onDismiss: () -> Unit) {
    val block by
        produceState<ResolvedCodeBlock?>(null, turns, code) {
            findCodeBlock(turns, code.messageId, code.blockIndex)?.let { value = it }
        }
    block?.let { CodeSheet(it.code, it.language, onDismiss = onDismiss) }
}

/** The tree sheet of [session], whose rows are read again whenever the tree changes. */
@Composable
internal fun OpenedTree(
    session: OpenSession,
    navigable: Boolean,
    labelable: Boolean,
    onSelect: (TreeRow) -> Unit,
    onSaveLabel: (id: String, label: String) -> Unit,
    onDismiss: () -> Unit,
) {
    val rows by
        produceState<List<TreeRow>?>(null, session, session.status.treeRevision) {
            value = session.tree()
        }
    rows?.let {
        SessionTreeSheet(
            rows = it,
            pathCount = session.status.pathCount,
            navigable = navigable,
            labelable = labelable,
            onSelect = onSelect,
            onSaveLabel = onSaveLabel,
            onDismiss = onDismiss,
        )
    }
}
