package io.github.mistvesper.lemma.ui.session

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DrawerState
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaConfirmDialog
import io.github.mistvesper.lemma.ui.components.controlSurface
import java.time.LocalDate
import java.time.ZoneId

/** The width of the session drawer, by which it pushes the session beside it when open. */
internal val SESSION_DRAWER_WIDTH = 280.dp

/**
 * The drawer listing sessions by recency under explicit [state], each with its time or its marker,
 * and the new session and settings buttons; a back gesture closes the open [drawerState]. Deleting
 * a session asks for confirmation first, unless the session is gone meanwhile, and the rename
 * dialog of [renaming] stays open while the engine rejects the title.
 */
@Composable
internal fun SessionDrawer(
    drawerState: DrawerState,
    state: SessionListState,
    currentSessionId: String?,
    renaming: RenameDialogState?,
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
    val timeZone = remember { ZoneId.systemDefault() }
    ModalDrawerSheet(
        drawerState = drawerState,
        drawerShape =
            LemmaTheme.shapes.lg.copy(
                topStart = CornerSize(0.dp),
                bottomStart = CornerSize(0.dp),
            ),
        drawerContainerColor = LemmaTheme.colors.surface,
        drawerContentColor = LemmaTheme.colors.text,
        windowInsets = WindowInsets(0, 0, 0, 0),
        modifier = Modifier.width(SESSION_DRAWER_WIDTH),
    ) {
        Column(
            modifier =
                Modifier.fillMaxSize()
                    .windowInsetsPadding(
                        WindowInsets.safeDrawing.only(
                            WindowInsetsSides.Vertical + WindowInsetsSides.Start
                        )
                    )
                    .padding(16.dp)
        ) {
            Text(
                text = stringResource(R.string.session_list_title),
                style = LemmaTheme.typography.display,
                color = LemmaTheme.colors.text,
            )
            Spacer(modifier = Modifier.height(14.dp))
            NewSessionRow(onClick = onNewSession)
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
                            FailureNoticeText(state.notice, centered = true)
                            LemmaButton(
                                text = stringResource(R.string.common_retry),
                                onClick = onRetry,
                                variant = LemmaButtonVariant.Secondary,
                            )
                        }
                    }
                is SessionListState.Ready if state.sessions.isEmpty() ->
                    Box(
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = stringResource(R.string.session_no_sessions),
                            style = LemmaTheme.typography.body,
                            color = LemmaTheme.colors.textTertiary,
                        )
                    }
                is SessionListState.Ready -> {
                    val today = remember(state.sessions) { LocalDate.now(timeZone) }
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
                                    color = LemmaTheme.colors.textTertiary,
                                    modifier =
                                        Modifier.padding(start = 12.dp, top = 12.dp, bottom = 4.dp),
                                )
                            }
                            items(group.sessions, key = { it.session.id }) { (session, marker) ->
                                SessionRow(
                                    session = session,
                                    time = formatSessionTime(session.updatedAt, today, timeZone),
                                    marker = marker,
                                    selected = session.id == currentSessionId,
                                    onSelect = { onSelectSession(session) },
                                    onRename = { onOpenRename(session) },
                                    onDelete = { deleting = session },
                                )
                            }
                        }
                    }
                }
                SessionListState.Loading ->
                    Box(
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator(color = LemmaTheme.colors.brand)
                    }
            }
            Spacer(modifier = Modifier.height(12.dp))
            HorizontalDivider(color = LemmaTheme.colors.border)
            Spacer(modifier = Modifier.height(8.dp))
            AppSettingsRow(onClick = onOpenSettings)
        }
    }

    renaming?.let { rename ->
        key(rename.attemptId) {
            RenameSessionDialog(
                title = rename.session.title,
                titleError = rename.titleError,
                error = rename.error,
                onSave = onRename,
                onDismiss = onCloseRename,
                saving = rename.saving,
            )
        }
    }
    deleting
        ?.takeIf { state.mayList(it.id) }
        ?.let { session ->
            LemmaConfirmDialog(
                title = stringResource(R.string.session_delete_title),
                description = stringResource(R.string.session_delete_description),
                confirmLabel = stringResource(R.string.common_delete),
                dismissLabel = stringResource(R.string.common_cancel),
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
private fun NewSessionRow(onClick: () -> Unit) {
    val interactionSource = remember { MutableInteractionSource() }
    Row(
        modifier =
            Modifier.fillMaxWidth()
                .heightIn(min = 48.dp)
                .controlSurface(interactionSource, LemmaTheme.shapes.lg)
                .clickable(
                    interactionSource = interactionSource,
                    indication = LocalIndication.current,
                    role = Role.Button,
                    onClick = onClick,
                )
                .padding(horizontal = 12.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painter = painterResource(R.drawable.icon_message_circle_plus),
            contentDescription = null,
            tint = LemmaTheme.colors.textSecondary,
            modifier = Modifier.size(18.dp),
        )
        Text(
            text = stringResource(R.string.sidebar_new_session),
            style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
            color = LemmaTheme.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
@ReadOnlyComposable
private fun SessionPeriod.label(): String =
    stringResource(
        when (this) {
            SessionPeriod.Today -> R.string.session_today
            SessionPeriod.Yesterday -> R.string.session_yesterday
            SessionPeriod.Last7Days -> R.string.session_last7_days
            SessionPeriod.Earlier -> R.string.session_earlier
        }
    )

@Composable
private fun AppSettingsRow(onClick: () -> Unit) {
    Row(
        modifier =
            Modifier.fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(LemmaTheme.shapes.md)
                .clickable(role = Role.Button, onClick = onClick)
                .padding(horizontal = 12.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painter = painterResource(R.drawable.icon_settings),
            contentDescription = null,
            tint = LemmaTheme.colors.textSecondary,
            modifier = Modifier.size(18.dp),
        )
        Text(
            text = stringResource(R.string.common_settings),
            style = LemmaTheme.typography.body,
            color = LemmaTheme.colors.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
