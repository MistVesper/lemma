package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.ui.components.LemmaConfirmDialog

@Composable
internal fun ProviderDiscardDialog(
    open: Boolean,
    onDiscard: () -> Unit,
    onDismiss: () -> Unit,
) {
    if (!open) return
    LemmaConfirmDialog(
        title = stringResource(R.string.provider_discard_title),
        description = stringResource(R.string.provider_discard_desc),
        confirmLabel = stringResource(R.string.provider_discard),
        dismissLabel = stringResource(R.string.provider_keep_editing),
        destructive = true,
        onConfirm = onDiscard,
        onDismiss = onDismiss,
    )
}
