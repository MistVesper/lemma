package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaDialog
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaTextField

/** The dialog showing the fixed [identifier] of a provider and editing its name over [rename]. */
@Composable
internal fun RenameProviderDialog(identifier: String, rename: ProviderRename) {
    val name = rename.draft ?: return
    LemmaDialog(
        title = stringResource(R.string.provider_rename),
        dismissLabel = stringResource(R.string.common_cancel),
        confirmLabel = stringResource(R.string.common_save),
        onConfirm = rename::save,
        onDismiss = rename::close,
        confirmEnabled = rename.changed && !rename.saving,
    ) {
        Spacer(modifier = Modifier.height(16.dp))
        LemmaField(
            label = stringResource(R.string.provider_identifier),
            description = stringResource(R.string.provider_identifier_desc),
        ) {
            LemmaTextField(value = identifier, onValueChange = {}, enabled = false)
        }
        Spacer(modifier = Modifier.height(16.dp))
        LemmaField(label = stringResource(R.string.provider_name)) {
            LemmaTextField(
                value = name,
                onValueChange = { rename.draft = it },
                placeholder = identifier,
            )
        }
        FailureNoticeText(rename.error)
    }
}
