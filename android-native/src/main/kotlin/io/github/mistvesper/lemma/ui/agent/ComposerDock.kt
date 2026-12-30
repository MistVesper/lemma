package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.surface.DockView
import io.github.mistvesper.lemma.surface.FailureAction
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText

/**
 * The [dock] notice atop the composer: the rewind banner, whose action calls [onRestore], or the
 * actions that resolve a failed turn, where a retry asks its question again on [model] and shortens
 * a long model name to leave room for the other actions. Switching the model is offered while it
 * [canSwitchModel].
 */
@Composable
internal fun ComposerDock(
    dock: DockView,
    model: String?,
    canSwitchModel: Boolean,
    onRestore: () -> Unit,
    onRetry: (questionId: String) -> Unit,
    onSwitchModel: () -> Unit,
    onOpenEndpoint: (endpointId: String?) -> Unit,
    onNewSession: () -> Unit,
) {
    when (dock) {
        DockView.Rewinding ->
            DockSection(message = stringResource(R.string.session_rewind_banner)) {
                ComposerAction(
                    text = stringResource(R.string.session_rewind_restore),
                    primary = false,
                    onClick = onRestore,
                )
            }
        is DockView.TurnFailed -> {
            val turn = dock.v1
            val actions =
                turn.actions.filter { action ->
                    when (action) {
                        FailureAction.RETRY -> model != null && turn.questionId != null
                        FailureAction.SWITCH_MODEL -> canSwitchModel
                        FailureAction.OPEN_PROVIDER_SETTINGS,
                        FailureAction.NEW_SESSION -> true
                    }
                }
            if (actions.isEmpty()) return
            DockSection(message = null) {
                actions.forEach { action ->
                    ComposerAction(
                        text = action.label(model),
                        primary = action == FailureAction.RETRY,
                        onClick = {
                            when (action) {
                                FailureAction.RETRY -> turn.questionId?.let(onRetry)
                                FailureAction.SWITCH_MODEL -> onSwitchModel()
                                FailureAction.OPEN_PROVIDER_SETTINGS ->
                                    onOpenEndpoint(turn.model?.endpointId)
                                FailureAction.NEW_SESSION -> onNewSession()
                            }
                        },
                        modifier =
                            if (action == FailureAction.RETRY) Modifier.weight(1f, fill = false)
                            else Modifier,
                    )
                }
            }
        }
    }
}

/** The [notice] why the providers could not be loaded, whose action calls [onRetry]. */
@Composable
internal fun ProvidersFailedDock(notice: FailureNotice, onRetry: () -> Unit) {
    ComposerSection {
        FailureNoticeText(
            notice,
            modifier = Modifier.padding(start = 14.dp, end = 14.dp, top = 8.dp),
        )
        DockActions {
            ComposerAction(
                text = stringResource(R.string.common_retry),
                primary = true,
                onClick = onRetry,
            )
        }
    }
}

/** A composer section with a [message], announced when it appears, above the [actions]. */
@Composable
private fun DockSection(message: String?, actions: @Composable RowScope.() -> Unit) {
    ComposerSection {
        message?.let {
            Text(
                text = it,
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.textSecondary,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier =
                    Modifier.fillMaxWidth()
                        .semantics { liveRegion = LiveRegionMode.Polite }
                        .padding(start = 14.dp, end = 14.dp, top = 8.dp),
            )
        }
        DockActions(actions)
    }
}

@Composable
private fun DockActions(actions: @Composable RowScope.() -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.End),
        verticalAlignment = Alignment.CenterVertically,
        content = actions,
    )
}

@Composable
@ReadOnlyComposable
private fun FailureAction.label(model: String?): String =
    when (this) {
        FailureAction.RETRY ->
            if (model == null) stringResource(R.string.common_retry)
            else stringResource(R.string.session_retry_with_model, model)
        FailureAction.SWITCH_MODEL -> stringResource(R.string.session_switch_model_retry)
        FailureAction.OPEN_PROVIDER_SETTINGS ->
            stringResource(R.string.session_open_provider_settings)
        FailureAction.NEW_SESSION -> stringResource(R.string.sidebar_new_session)
    }
