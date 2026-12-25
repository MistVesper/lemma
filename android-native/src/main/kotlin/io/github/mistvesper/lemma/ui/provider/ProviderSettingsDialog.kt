package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaDialog
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaTextField

/** The dialog showing a provider's fixed [identifier] and editing its [name]. */
@Composable
internal fun ProviderSettingsDialog(
    identifier: String,
    name: String,
    onNameChange: (String) -> Unit,
    error: FailureNotice?,
    saveEnabled: Boolean,
    onSave: () -> Unit,
    onDismiss: () -> Unit,
) {
    LemmaDialog(
        title = stringResource(R.string.provider_settings_title),
        dismissLabel = stringResource(R.string.common_cancel),
        confirmLabel = stringResource(R.string.common_save),
        onConfirm = onSave,
        onDismiss = onDismiss,
        confirmEnabled = saveEnabled,
    ) {
        Spacer(modifier = Modifier.height(16.dp))
        LemmaField(
            label = stringResource(R.string.provider_identifier),
            description = stringResource(R.string.provider_identifier_hint),
        ) {
            LemmaTextField(value = identifier, onValueChange = {}, enabled = false)
        }
        Spacer(modifier = Modifier.height(16.dp))
        LemmaField(
            label = stringResource(R.string.provider_name),
            description = stringResource(R.string.provider_name_desc),
        ) {
            LemmaTextField(
                value = name,
                onValueChange = onNameChange,
                placeholder = stringResource(R.string.provider_name_placeholder),
            )
        }
        FailureNoticeText(error)
    }
}
