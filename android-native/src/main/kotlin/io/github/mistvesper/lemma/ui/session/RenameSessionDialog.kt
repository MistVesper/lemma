package io.github.mistvesper.lemma.ui.session

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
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
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.ui.components.ErrorLine
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaDialog
import io.github.mistvesper.lemma.ui.components.LemmaTextField

/**
 * The dialog editing a session title, focused and starting from [title]; [titleError] is the
 * violation the engine reported for the title and [error] what it reported apart from the title.
 * Nothing more can be saved while it is [saving].
 */
@Composable
internal fun RenameSessionDialog(
    title: String,
    titleError: UiText?,
    error: FailureNotice?,
    onSave: (String) -> Unit,
    onDismiss: () -> Unit,
    saving: Boolean = false,
) {
    var value by rememberSaveable { mutableStateOf(title) }
    val focusRequester = remember { FocusRequester() }
    LemmaDialog(
        title = stringResource(R.string.session_rename),
        dismissLabel = stringResource(R.string.common_cancel),
        confirmLabel = stringResource(R.string.common_save),
        onConfirm = { onSave(value) },
        onDismiss = onDismiss,
        confirmEnabled = !saving,
    ) {
        Spacer(modifier = Modifier.height(16.dp))
        Column {
            LemmaTextField(
                value = value,
                onValueChange = { value = it },
                placeholder = stringResource(R.string.sidebar_new_session),
                isError = titleError != null,
                focusRequester = focusRequester,
            )
            ErrorLine(titleError, modifier = Modifier.padding(top = 4.dp))
            FailureNoticeText(error, modifier = Modifier.padding(top = 4.dp))
        }
        SideEffect(Unit) { focusRequester.requestFocus() }
    }
}
