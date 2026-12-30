package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.client.SUPPORTED_API_FORMATS
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.pageInsets

/**
 * The page creating a provider; [onOpenEndpoint] receives the ID of the endpoint of the stored
 * provider. A save the engine refuses scrolls to the first field it reported.
 */
@Composable
internal fun NewProviderScreen(
    viewModel: NewProviderViewModel,
    onBack: () -> Unit,
    onOpenEndpoint: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val created = viewModel.created
    SideEffect(created) { created?.let { onOpenEndpoint(it.endpoints.first().id) } }
    val refusalId = (viewModel.submission as? CreateProviderState.Refused)?.attemptId
    val identifierView = remember { BringIntoViewRequester() }
    val baseUrlView = remember { BringIntoViewRequester() }
    LaunchedEffect(refusalId) {
        if (refusalId == null) return@LaunchedEffect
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
                LemmaField(label = stringResource(R.string.provider_api_format)) {
                    ApiFormatPicker(
                        apiFormat = viewModel.apiFormat,
                        options = SUPPORTED_API_FORMATS,
                        onSelect = { viewModel.apiFormat = it },
                    )
                }
                LemmaField(
                    label = stringResource(R.string.provider_identifier),
                    description = stringResource(R.string.provider_identifier_desc),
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
                LemmaField(label = stringResource(R.string.provider_name)) {
                    LemmaTextField(
                        value = viewModel.name,
                        onValueChange = { viewModel.name = it },
                        placeholder =
                            viewModel.identifier.trim().ifEmpty {
                                stringResource(R.string.provider_identifier_placeholder)
                            },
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
        CreateFooter(
            busy = viewModel.saving,
            onCreate = viewModel::save,
            onCancel = onBack,
            modifier = Modifier.navigationBarsPadding(),
        )
    }
}

/** The bar under the form with its cancel and create actions. */
@Composable
private fun CreateFooter(
    busy: Boolean,
    onCreate: () -> Unit,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        color = LemmaTheme.colors.surface,
        contentColor = LemmaTheme.colors.text,
    ) {
        Column {
            HorizontalDivider(color = LemmaTheme.colors.border)
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
            ) {
                LemmaButton(
                    text = stringResource(R.string.common_cancel),
                    onClick = onCancel,
                    variant = LemmaButtonVariant.Secondary,
                    enabled = !busy,
                )
                LemmaButton(
                    text = stringResource(R.string.provider_create_action),
                    onClick = onCreate,
                    enabled = !busy,
                )
            }
        }
    }
}

/** Scrolls the field into view after the next frame, which lays out its new error line. */
private suspend fun BringIntoViewRequester.bringIntoViewOnceLaidOut() {
    withFrameNanos {}
    bringIntoView()
}
