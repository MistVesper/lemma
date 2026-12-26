package io.github.mistvesper.lemma.ui.session

import androidx.compose.foundation.layout.Box
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.navigationevent.NavigationEventInfo
import androidx.navigationevent.compose.NavigationBackHandler
import androidx.navigationevent.compose.rememberNavigationEventState
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlinx.coroutines.launch

/**
 * The session list of [sessions] in a drawer that pushes [content] aside as it opens, which shows
 * the open session and receives the action that opens the drawer; [sessions] opens the session a
 * row selects. A back press closes the open or opening drawer, and calls [onBackAtRoot] otherwise.
 */
@Composable
internal fun SessionScreen(
    sessions: SessionListViewModel,
    openSessionId: String?,
    onNewSession: () -> Unit,
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier,
    onBackAtRoot: () -> Unit = {},
    content: @Composable (openDrawer: () -> Unit) -> Unit,
) {
    val drawerState = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val towardEnd = if (LocalLayoutDirection.current == LayoutDirection.Ltr) 1 else -1

    NavigationBackHandler(
        state = rememberNavigationEventState(NavigationEventInfo.None),
        onBackCompleted = {
            if (drawerState.targetValue == DrawerValue.Open) scope.launch { drawerState.close() }
            else onBackAtRoot()
        },
    )

    ModalNavigationDrawer(
        drawerState = drawerState,
        modifier = modifier,
        scrimColor = LemmaTheme.colors.scrim,
        drawerContent = {
            SessionDrawer(
                state = sessions.state,
                currentSessionId = openSessionId,
                renaming = sessions.renaming,
                renameTitleError = sessions.renameTitleError,
                renameError = sessions.renameError,
                onRetry = sessions::retry,
                onNewSession = {
                    scope.launch { drawerState.close() }
                    onNewSession()
                },
                onSelectSession = { session ->
                    scope.launch { drawerState.close() }
                    sessions.selectSession(session)
                },
                onOpenRename = sessions::openRename,
                onRename = sessions::renameSession,
                onCloseRename = sessions::closeRename,
                onDeleteSession = sessions::deleteSession,
                onOpenSettings = {
                    scope.launch { drawerState.close() }
                    onOpenSettings()
                },
            )
        },
    ) {
        Box(
            modifier =
                Modifier.graphicsLayer {
                    translationX =
                        towardEnd *
                            drawerPush(drawerState.currentOffset, SESSION_DRAWER_WIDTH.toPx())
                }
        ) {
            content {
                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                scope.launch { drawerState.open() }
            }
        }
    }
}

/**
 * How far a drawer of [width] whose start edge is at [offset] pushes the content: from nothing
 * while it is closed, or not laid out yet, to its whole width once it is open.
 */
private fun drawerPush(offset: Float, width: Float): Float =
    if (offset.isNaN()) 0f else (width + offset).coerceIn(0f, width)
