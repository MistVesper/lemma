package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.ui.components.LemmaField

/** The API format of [provider], which [onSwitch] changes when the provider has several. */
@Composable
internal fun ProviderFormatField(
    provider: Provider,
    onSwitch: (ApiFormat) -> Unit,
    modifier: Modifier = Modifier,
) {
    val switchable = provider.formats.size > 1
    LemmaField(
        label = stringResource(R.string.provider_api_format),
        description =
            stringResource(
                if (switchable) R.string.provider_api_format_switch_desc
                else R.string.provider_api_format_desc
            ),
        modifier = modifier,
    ) {
        ApiFormatPicker(
            apiFormat = provider.apiFormat,
            options = provider.formats,
            onSelect = onSwitch,
            enabled = switchable,
        )
    }
}
