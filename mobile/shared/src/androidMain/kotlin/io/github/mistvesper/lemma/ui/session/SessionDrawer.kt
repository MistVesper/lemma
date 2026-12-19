package io.github.mistvesper.lemma.ui.session

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.lemma.client.epochMillis
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaConfirmDialog
import kotlin.time.Clock
import kotlinx.datetime.TimeZone
import kotlinx.datetime.todayIn
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.common_cancel
import lemma.mobile.shared.generated.resources.common_retry
import lemma.mobile.shared.generated.resources.icon_settings
import lemma.mobile.shared.generated.resources.session_delete
import lemma.mobile.shared.generated.resources.session_delete_description
import lemma.mobile.shared.generated.resources.session_delete_title
import lemma.mobile.shared.generated.resources.session_earlier
import lemma.mobile.shared.generated.resources.session_last7_days
import lemma.mobile.shared.generated.resources.session_list_title
import lemma.mobile.shared.generated.resources.session_today
import lemma.mobile.shared.generated.resources.session_yesterday
import lemma.mobile.shared.generated.resources.sidebar_app_settings
import lemma.mobile.shared.generated.resources.sidebar_new_session
import org.jetbrains.compose.resources.stringResource

/**
 * The drawer listing sessions by recency under explicit [state], each with its time or the marker
 * [markerOf] gives it, and the new session and settings buttons; deleting a session asks for
 * confirmation first, and the rename dialog of [renaming] stays open while the engine rejects the
 * title.
 */
@Composable
internal fun SessionDrawer(
    state: SessionListState,
    currentSessionId: String?,
    markerOf: (Session) -> SessionMarker?,
    renaming: Session?,
    renameTitleError: UiText?,
    renameError: FailureNotice?,
    onRetry: () -> Unit,
    onNewSession: () -> Unit,
    onSelectSession: (Session) -> Unit,
    onOpenRename: (Session) -> Unit,
    onRename: (String) -> Unit,
    onCloseRename: () -> Unit,
    onDeleteSession: (Session) -> Unit,
    onOpenSettings: () -> Unit,
) {
    var deleting by remember { mutableStateOf<Session?>(null) }
    val timeZone = remember { TimeZone.currentSystemDefault() }
    ModalDrawerSheet(
        drawerContainerColor = LemmaTheme.colors.sidebar,
        modifier = Modifier.width(280.dp),
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(16.dp)) {
            Text(
                text = stringResource(Res.string.session_list_title),
                style = LemmaTheme.typography.display,
                color = LemmaTheme.colors.foreground,
            )
            Spacer(modifier = Modifier.height(16.dp))
            LemmaButton(
                text = stringResource(Res.string.sidebar_new_session),
                onClick = onNewSession,
                modifier = Modifier.fillMaxWidth(),
                variant = LemmaButtonVariant.Primary,
            )
            Spacer(modifier = Modifier.height(8.dp))
            when (state) {
                is SessionListState.Error ->
                    Box(
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                        contentAlignment = Alignment.Center,
                    ) {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            FailureNoticeText(state.notice)
                            LemmaButton(
                                text = stringResource(Res.string.common_retry),
                                onClick = onRetry,
                            )
                        }
                    }
                is SessionListState.Ready -> {
                    val today = remember(state.sessions) { Clock.System.todayIn(timeZone) }
                    val groups =
                        remember(state.sessions, today) {
                            groupSessions(state.sessions, today, timeZone)
                        }
                    LazyColumn(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        for (group in groups) {
                            item(key = group.period.name) {
                                Text(
                                    text = group.period.label(),
                                    style =
                                        LemmaTheme.typography.caption.copy(
                                            fontWeight = FontWeight.Medium
                                        ),
                                    color = LemmaTheme.colors.subtleForeground,
                                    modifier =
                                        Modifier.padding(start = 12.dp, top = 12.dp, bottom = 4.dp),
                                )
                            }
                            items(group.sessions, key = { it.id }) { session ->
                                val updatedAt =
                                    if (session.hasUpdatedAt()) session.updatedAt.epochMillis()
                                    else 0L
                                SessionRow(
                                    session = session,
                                    time = formatSessionTime(updatedAt, today, timeZone),
                                    marker = markerOf(session),
                                    selected = session.id == currentSessionId,
                                    onSelect = { onSelectSession(session) },
                                    onRename = { onOpenRename(session) },
                                    onDelete = { deleting = session },
                                )
                            }
                        }
                    }
                }
                else ->
                    Box(
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator(color = LemmaTheme.colors.brand)
                    }
            }
            Spacer(modifier = Modifier.height(12.dp))
            LemmaButton(
                text = stringResource(Res.string.sidebar_app_settings),
                onClick = onOpenSettings,
                modifier = Modifier.fillMaxWidth(),
                variant = LemmaButtonVariant.Secondary,
                icon = Res.drawable.icon_settings,
            )
        }
    }

    renaming?.let { session ->
        RenameSessionDialog(
            title = session.title,
            titleError = renameTitleError,
            error = renameError,
            onSave = onRename,
            onDismiss = onCloseRename,
        )
    }
    deleting?.let { session ->
        LemmaConfirmDialog(
            title = stringResource(Res.string.session_delete_title),
            description = stringResource(Res.string.session_delete_description),
            confirmLabel = stringResource(Res.string.session_delete),
            dismissLabel = stringResource(Res.string.common_cancel),
            onConfirm = {
                deleting = null
                onDeleteSession(session)
            },
            onDismiss = { deleting = null },
            destructive = true,
        )
    }
}

@Composable
private fun SessionPeriod.label(): String =
    stringResource(
        when (this) {
            SessionPeriod.Today -> Res.string.session_today
            SessionPeriod.Yesterday -> Res.string.session_yesterday
            SessionPeriod.Last7Days -> Res.string.session_last7_days
            SessionPeriod.Earlier -> Res.string.session_earlier
        }
    )
