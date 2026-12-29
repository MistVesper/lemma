package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.ui.components.LemmaConfirmDialog
import io.github.mistvesper.lemma.ui.components.label

/** The dialog that asks to confirm [removal] on the page of the [apiFormat] endpoint. */
@Composable
internal fun ProviderRemovalDialog(
    removal: ProviderRemoval,
    apiFormat: ApiFormat,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    LemmaConfirmDialog(
        title =
            when (removal) {
                ProviderRemoval.Reset -> stringResource(R.string.provider_reset_title)
                ProviderRemoval.Format ->
                    stringResource(R.string.provider_remove_format_title, apiFormat.label())
                ProviderRemoval.Provider -> stringResource(R.string.provider_delete_title)
            },
        description =
            stringResource(
                when (removal) {
                    ProviderRemoval.Reset -> R.string.provider_reset_description
                    ProviderRemoval.Format -> R.string.provider_remove_format_desc
                    ProviderRemoval.Provider -> R.string.provider_delete_description
                }
            ),
        confirmLabel =
            stringResource(
                when (removal) {
                    ProviderRemoval.Reset -> R.string.provider_reset_preset
                    ProviderRemoval.Format -> R.string.provider_remove_format
                    ProviderRemoval.Provider -> R.string.common_delete
                }
            ),
        dismissLabel = stringResource(R.string.common_cancel),
        destructive = true,
        onConfirm = onConfirm,
        onDismiss = onDismiss,
    )
}
