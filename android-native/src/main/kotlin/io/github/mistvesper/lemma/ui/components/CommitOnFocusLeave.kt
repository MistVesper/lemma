package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.focusGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.focus.onFocusChanged

private var suppressingFocusLeaveCommit = false

/**
 * Calls [onCommit] once the focus leaves every field in this element; moving between its fields
 * keeps their edits together, because the group itself holds the focus meanwhile.
 */
@Composable
internal fun Modifier.commitOnFocusLeave(onCommit: () -> Unit): Modifier {
    var focused by remember { mutableStateOf(false) }
    return onFocusChanged {
        val left = focused && !it.hasFocus
        focused = it.hasFocus
        if (left && !suppressingFocusLeaveCommit) onCommit()
    }
        .focusGroup()
}

/**
 * Clears Compose focus without firing an enclosing [commitOnFocusLeave], used when a field's Done
 * action commits the same edits directly.
 */
internal fun clearFocusWithoutCommit(focusManager: FocusManager) {
    suppressingFocusLeaveCommit = true
    try {
        focusManager.clearFocus()
    } finally {
        suppressingFocusLeaveCommit = false
    }
}
