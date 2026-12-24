package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import io.github.mistvesper.lemma.surface.SurfaceInput
import io.github.mistvesper.lemma.surface.TreeRow
import io.github.mistvesper.lemma.surface.TurnView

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
