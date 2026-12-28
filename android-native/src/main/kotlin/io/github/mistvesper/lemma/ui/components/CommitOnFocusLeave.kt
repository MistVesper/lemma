package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.focusGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged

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
        if (left) onCommit()
    }
        .focusGroup()
}
