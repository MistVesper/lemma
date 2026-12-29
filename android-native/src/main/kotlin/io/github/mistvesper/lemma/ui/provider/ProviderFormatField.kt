package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.ui.components.LemmaField

/** The [apiFormat] of the open endpoint of [provider]; [onOpen] opens another one it has. */
@Composable
internal fun ProviderFormatField(
    provider: Provider,
    apiFormat: ApiFormat,
    onOpen: (ApiFormat) -> Unit,
    modifier: Modifier = Modifier,
) {
    val switchable = provider.endpoints.size > 1
    LemmaField(
        label = stringResource(R.string.provider_api_format),
        description = if (switchable) null else stringResource(R.string.provider_api_format_desc),
        modifier = modifier,
    ) {
        ApiFormatPicker(
            apiFormat = apiFormat,
            options = provider.endpoints.map { it.apiFormat },
            onSelect = onOpen,
            enabled = switchable,
        )
    }
}
