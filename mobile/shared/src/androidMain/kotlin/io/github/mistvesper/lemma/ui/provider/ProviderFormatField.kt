package io.github.mistvesper.lemma.ui.provider

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.ui.components.LemmaField
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.provider_api_format
import lemma.mobile.shared.generated.resources.provider_api_format_desc
import lemma.mobile.shared.generated.resources.provider_api_format_switch_desc
import org.jetbrains.compose.resources.stringResource

/** The API format of [provider], which [onSwitch] changes when the provider has several. */
@Composable
internal fun ProviderFormatField(
    provider: Provider,
    onSwitch: (ApiFormat) -> Unit,
    modifier: Modifier = Modifier,
) {
    val switchable = provider.formats.size > 1
    LemmaField(
        label = stringResource(Res.string.provider_api_format),
        description =
            stringResource(
                if (switchable) Res.string.provider_api_format_switch_desc
                else Res.string.provider_api_format_desc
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
