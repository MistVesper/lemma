package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.navigationevent.NavigationEventInfo
import androidx.navigationevent.compose.NavigationBackHandler
import androidx.navigationevent.compose.rememberNavigationEventState
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlinx.coroutines.launch

/** Puts the 32 dp pill 10 dp below the top bar, inside its 48 dp touch target. */
private val STATUS_TOP = 2.dp

/**
 * A settings page titled [title], over an optional [subtitle], whose edits save themselves through
 * [autoSave], with their status floating over [content] below the top bar and its [actions].
 * Leaving the page or the app saves the pending edits; the page asks to discard them only when the
 * engine refused them.
 */
@Composable
internal fun AutoSavePage(
    title: String,
    autoSave: AutoSave,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    actions: @Composable RowScope.() -> Unit = {},
    content: @Composable BoxScope.() -> Unit,
) {
    val scope = rememberCoroutineScope()
    val focusManager = LocalFocusManager.current
    val imeVisible = WindowInsets.ime.getBottom(LocalDensity.current) > 0
    var wasImeVisible by remember { mutableStateOf(imeVisible) }
    var confirmingDiscard by rememberSaveable { mutableStateOf(false) }
    val leave: () -> Unit = {
        if (autoSave.hasUnsaved) {
            scope.launch { if (autoSave.flush()) onBack() else confirmingDiscard = true }
        } else {
            onBack()
        }
    }

    SideEffect(imeVisible) {
        if (wasImeVisible && !imeVisible) focusManager.clearFocus()
        wasImeVisible = imeVisible
    }
    NavigationBackHandler(
        state = rememberNavigationEventState(NavigationEventInfo.None),
        isBackEnabled = autoSave.hasUnsaved,
        onBackCompleted = leave,
    )
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) { autoSave.commit() }

    Column(
        modifier = modifier.fillMaxSize().background(LemmaTheme.colors.surfaceLow).pageInsets()
    ) {
        LemmaTopBar(title = title, onBack = leave, subtitle = subtitle, actions = actions)
        Box(
            modifier =
                Modifier.weight(1f).fillMaxWidth().pointerInput(focusManager) {
                    detectTapGestures(onTap = { focusManager.clearFocus() })
                }
        ) {
            content()
            SaveStatusPill(
                status = autoSave.queue.status,
                onRetry = autoSave.queue::retry,
                onRevert = autoSave::discard,
                modifier = Modifier.align(Alignment.TopCenter).padding(top = STATUS_TOP).zIndex(1f),
            )
        }
    }

    if (confirmingDiscard) {
        LemmaConfirmDialog(
            title = stringResource(R.string.provider_discard_title),
            description = stringResource(R.string.common_discard_changes_desc),
            confirmLabel = stringResource(R.string.provider_discard),
            dismissLabel = stringResource(R.string.provider_keep_editing),
            destructive = true,
            onConfirm = {
                confirmingDiscard = false
                autoSave.discard()
                onBack()
            },
            onDismiss = { confirmingDiscard = false },
        )
    }
}
