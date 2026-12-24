package io.github.mistvesper.lemma.ui.agent

import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboard
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.plainTextClipEntry
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.common_copy_details
import org.jetbrains.compose.resources.stringResource

/**
 * Shows [notice] in [snackbar] and calls [onDismiss] once the snackbar closes; a failure that
 * carries a detail offers to copy that detail.
 */
@Composable
internal fun FailureSnackbar(
    notice: FailureNotice?,
    snackbar: SnackbarHostState,
    onDismiss: () -> Unit,
) {
    val shown = notice?.let { it to it.text.text() }
    val clipboard = LocalClipboard.current
    val copyLabel = stringResource(Res.string.common_copy_details)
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
        if (result == SnackbarResult.ActionPerformed) {
            clipboard.setClipEntry(plainTextClipEntry(current.first.detail))
        }
        dismiss()
    }
}

/** Where the failures of [snackbar] appear; a sheet covering the stage needs its own. */
@Composable
internal fun FailureSnackbarHost(snackbar: SnackbarHostState, modifier: Modifier = Modifier) {
    SnackbarHost(hostState = snackbar, modifier = modifier) {
        Snackbar(
            snackbarData = it,
            shape = LemmaTheme.shapes.md,
            containerColor = LemmaTheme.colors.surface,
            contentColor = LemmaTheme.colors.destructive,
        )
    }
}
