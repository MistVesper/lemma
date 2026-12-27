package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.client.SUPPORTED_API_FORMATS
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.SaveBar
import io.github.mistvesper.lemma.ui.components.pageInsets

/**
 * The page creating a provider; [onOpenProvider] receives the ID of the stored provider. A save the
 * engine refuses scrolls to the first field it reported.
 */
@Composable
internal fun NewProviderScreen(
    viewModel: NewProviderViewModel,
    onBack: () -> Unit,
    onOpenProvider: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val created = viewModel.created
    SideEffect(created) { created?.let { onOpenProvider(it.id) } }
    val identifierView = remember { BringIntoViewRequester() }
    val baseUrlView = remember { BringIntoViewRequester() }
    LaunchedEffect(viewModel.failedSaves) {
        when {
            viewModel.identifierError != null -> identifierView
            viewModel.baseUrlError != null -> baseUrlView
            else -> null
        }?.bringIntoViewOnceLaidOut()
    }

    Column(
        modifier = modifier.fillMaxSize().background(LemmaTheme.colors.surfaceLow).pageInsets()
    ) {
        LemmaTopBar(title = stringResource(R.string.provider_new_provider), onBack = onBack)
        Column(
            modifier =
                Modifier.weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            ProviderFormCard {
                LemmaField(
                    label = stringResource(R.string.provider_api_format),
                    description = stringResource(R.string.provider_api_format_desc),
                ) {
                    ApiFormatPicker(
                        apiFormat = viewModel.apiFormat,
                        options = SUPPORTED_API_FORMATS,
                        onSelect = { viewModel.apiFormat = it },
                    )
                }
                LemmaField(
                    label = stringResource(R.string.provider_identifier),
                    description = stringResource(R.string.provider_identifier_hint),
                    modifier = Modifier.bringIntoViewRequester(identifierView),
                    error = viewModel.identifierError?.text(),
                ) {
                    LemmaTextField(
                        value = viewModel.identifier,
                        onValueChange = viewModel::changeIdentifier,
                        placeholder = stringResource(R.string.provider_identifier_placeholder),
                        isError = viewModel.identifierError != null,
                    )
                }
                LemmaField(
                    label = stringResource(R.string.provider_name),
                    description = stringResource(R.string.provider_name_desc),
                ) {
                    LemmaTextField(
                        value = viewModel.name,
                        onValueChange = { viewModel.name = it },
                        placeholder = stringResource(R.string.provider_name_placeholder),
                    )
                }
                ProviderConnectionFields(
                    apiFormat = viewModel.apiFormat,
                    apiKey = viewModel.apiKey,
                    onApiKeyChange = { viewModel.apiKey = it },
                    baseUrl = viewModel.baseUrl,
                    onBaseUrlChange = viewModel::changeBaseUrl,
                    baseUrlError = viewModel.baseUrlError?.text(),
                    apiPath = viewModel.apiPath,
                    onApiPathChange = { viewModel.apiPath = it },
                    baseUrlModifier = Modifier.bringIntoViewRequester(baseUrlView),
                )
            }
            FailureNoticeText(viewModel.error)
        }
        SaveBar(
            message = stringResource(R.string.provider_new_provider_hint),
            busy = viewModel.saving,
            onSave = viewModel::save,
            onCancel = onBack,
            modifier = Modifier.navigationBarsPadding(),
        )
    }
}

/** Scrolls the field into view after the next frame, which lays out its new error line. */
private suspend fun BringIntoViewRequester.bringIntoViewOnceLaidOut() {
    withFrameNanos {}
    bringIntoView()
}
