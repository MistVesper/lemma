package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.surface.DockView
import io.github.mistvesper.lemma.surface.FailureAction
import io.github.mistvesper.lemma.theme.LemmaTheme
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.common_retry
import lemma.mobile.shared.generated.resources.session_open_provider_settings
import lemma.mobile.shared.generated.resources.session_retry_with_model
import lemma.mobile.shared.generated.resources.session_rewind_banner
import lemma.mobile.shared.generated.resources.session_rewind_restore
import lemma.mobile.shared.generated.resources.session_switch_model_retry
import lemma.mobile.shared.generated.resources.sidebar_new_session
import org.jetbrains.compose.resources.stringResource

/**
 * The [dock] notice atop the composer: the rewind banner, whose action calls [onRestore], or the
 * actions that resolve a failed turn, where a retry asks its question again on [model].
 */
@Composable
internal fun ComposerDock(
    dock: DockView,
    model: String?,
    onRestore: () -> Unit,
    onRetry: (questionId: String) -> Unit,
    onSwitchModel: () -> Unit,
    onOpenProvider: (providerId: String) -> Unit,
    onNewSession: () -> Unit,
) {
    when (dock) {
        DockView.Rewinding ->
            DockSection(message = stringResource(Res.string.session_rewind_banner)) {
                ComposerAction(
                    text = stringResource(Res.string.session_rewind_restore),
                    primary = false,
                    onClick = onRestore,
                )
            }
        is DockView.TurnFailed -> {
            val turn = dock.v1
            if (turn.actions.isEmpty()) return
            DockSection(message = null) {
                turn.actions.forEachIndexed { index, action ->
                    ComposerAction(
                        text = action.label(model ?: turn.model?.model),
                        primary = index == 0,
                        onClick = {
                            when (action) {
                                FailureAction.RETRY -> turn.questionId?.let(onRetry)
                                FailureAction.SWITCH_MODEL -> onSwitchModel()
                                FailureAction.OPEN_PROVIDER_SETTINGS ->
                                    turn.model?.let { onOpenProvider(it.providerId) }
                                FailureAction.NEW_SESSION -> onNewSession()
                            }
                        },
                    )
                }
            }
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
                color = LemmaTheme.colors.mutedForeground,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier =
                    Modifier.fillMaxWidth()
                        .semantics { liveRegion = LiveRegionMode.Polite }
                        .padding(start = 14.dp, end = 14.dp, top = 8.dp),
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.End),
            verticalAlignment = Alignment.CenterVertically,
            content = actions,
        )
    }
}

@Composable
private fun FailureAction.label(model: String?): String =
    when (this) {
        FailureAction.RETRY ->
            if (model == null) stringResource(Res.string.common_retry)
            else stringResource(Res.string.session_retry_with_model, model)
        FailureAction.SWITCH_MODEL -> stringResource(Res.string.session_switch_model_retry)
        FailureAction.OPEN_PROVIDER_SETTINGS ->
            stringResource(Res.string.session_open_provider_settings)
        FailureAction.NEW_SESSION -> stringResource(Res.string.sidebar_new_session)
    }
