package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.ui.components.LemmaDialog
import io.github.mistvesper.lemma.ui.components.LemmaTextField

/**
 * The dialog editing a tree row's bookmark, focused and starting from its [label]; saving empty
 * clears it.
 */
@Composable
internal fun TreeLabelDialog(label: String?, onSave: (String) -> Unit, onDismiss: () -> Unit) {
    var value by rememberSaveable { mutableStateOf(label.orEmpty()) }
    val focusRequester = remember { FocusRequester() }
    LemmaDialog(
        title =
            stringResource(
                if (label == null) R.string.session_tree_add_label
                else R.string.session_tree_edit_label
            ),
        dismissLabel = stringResource(R.string.common_cancel),
        confirmLabel = stringResource(R.string.common_save),
        onConfirm = { onSave(value) },
        onDismiss = onDismiss,
    ) {
        Spacer(modifier = Modifier.height(16.dp))
        LemmaTextField(
            value = value,
            onValueChange = { value = it },
            placeholder = stringResource(R.string.session_tree_label_placeholder),
            focusRequester = focusRequester,
        )
        SideEffect(Unit) { focusRequester.requestFocus() }
    }
}
