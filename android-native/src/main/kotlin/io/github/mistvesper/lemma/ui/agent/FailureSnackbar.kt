package io.github.mistvesper.lemma.ui.agent

import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.ui.components.copyPlainText

/**
 * Shows [notice] in [snackbar] and calls [onDismiss] once the snackbar closes; a failure that
 * carries a detail offers to copy that detail and surfaces a copy failure if the clipboard refuses.
 */
@Composable
internal fun FailureSnackbar(
    notice: FailureNotice?,
    snackbar: SnackbarHostState,
    onDismiss: () -> Unit,
) {
    val shown = notice?.let { it to it.text.text() }
    val clipboard = LocalClipboard.current
    val copyLabel = stringResource(R.string.common_copy_details)
    val copyFailedLabel = stringResource(R.string.common_copy_failed)
    val dismiss by rememberUpdatedState(onDismiss)
    LaunchedEffect(shown) {
        val current = shown ?: return@LaunchedEffect
        val action = if (current.first.detail.isEmpty()) null else copyLabel
        val result =
            snackbar.showSnackbar(
                current.second,
                actionLabel = action,
                duration = SnackbarDuration.Short,
            )
        if (
            result == SnackbarResult.ActionPerformed &&
                !clipboard.copyPlainText(current.first.detail)
        ) {
            snackbar.showSnackbar(copyFailedLabel, duration = SnackbarDuration.Short)
        }
        dismiss()
    }
}
