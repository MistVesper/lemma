package io.github.mistvesper.lemma.ui.components

import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import io.github.mistvesper.lemma.theme.LemmaTheme

/**
 * Where the messages of [snackbar] appear, in [contentColor]; a sheet covering the page needs its
 * own.
 */
@Composable
internal fun LemmaSnackbarHost(
    snackbar: SnackbarHostState,
    contentColor: Color,
    modifier: Modifier = Modifier,
) {
    SnackbarHost(hostState = snackbar, modifier = modifier) {
        Snackbar(
            snackbarData = it,
            shape = LemmaTheme.shapes.md,
            containerColor = LemmaTheme.colors.surfaceHigh,
            contentColor = contentColor,
            actionColor = LemmaTheme.colors.text,
        )
    }
}
