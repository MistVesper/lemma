package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaPasswordField
import io.github.mistvesper.lemma.ui.components.LemmaTextField

/**
 * The API key, base URL, and request path fields of a provider of [apiFormat]; [baseUrlError] is
 * the violation the engine reported for the base URL, and [baseUrlModifier] applies to its field.
 * [onDone] is the Done action of the keyboard in each field.
 */
@Composable
internal fun ProviderConnectionFields(
    apiFormat: ApiFormat,
    apiKey: String,
    onApiKeyChange: (String) -> Unit,
    baseUrl: String,
    onBaseUrlChange: (String) -> Unit,
    baseUrlError: String?,
    apiPath: String,
    onApiPathChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    baseUrlModifier: Modifier = Modifier,
    onDone: (() -> Unit)? = null,
) {
    val placeholders = connectionPlaceholders(apiFormat)
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(20.dp)) {
        LemmaField(
            label = stringResource(R.string.provider_api_key),
            description = stringResource(R.string.provider_api_key_desc),
        ) {
            LemmaPasswordField(
                value = apiKey,
                onValueChange = onApiKeyChange,
                placeholder = stringResource(R.string.provider_api_key_placeholder),
                onDone = onDone,
            )
        }
        LemmaField(
            label = stringResource(R.string.provider_base_url),
            description = stringResource(R.string.provider_base_url_desc),
            modifier = baseUrlModifier,
            error = baseUrlError,
        ) {
            LemmaTextField(
                value = baseUrl,
                onValueChange = onBaseUrlChange,
                placeholder = placeholders.baseUrl,
                isError = baseUrlError != null,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                onDone = onDone,
            )
        }
        LemmaField(
            label = stringResource(R.string.provider_api_path),
            description =
                stringResource(
                    if (apiFormat == ApiFormat.GOOGLE_GENERATIVE_AI)
                        R.string.provider_api_path_desc_google_generative_ai
                    else R.string.provider_api_path_desc
                ),
        ) {
            LemmaTextField(
                value = apiPath,
                onValueChange = onApiPathChange,
                placeholder = placeholders.apiPath,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                onDone = onDone,
            )
        }
    }
}
