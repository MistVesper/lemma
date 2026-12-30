package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSettingsGroup
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.pageInsets
import io.github.mistvesper.lemma.ui.components.settingsCard

/**
 * The providers by source, with every endpoint in view until the user collapses its provider;
 * [onOpen] receives the ID of an endpoint.
 */
@Composable
internal fun ProviderListScreen(
    viewModel: ProviderViewModel,
    onBack: () -> Unit,
    onOpen: (String) -> Unit,
    onNew: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var collapsed by rememberSaveable { mutableStateOf(emptyList<String>()) }
    val toggle: (String) -> Unit = { id ->
        collapsed = if (id in collapsed) collapsed - id else collapsed + id
    }
    val addFormat: (Provider) -> Unit = { provider ->
        viewModel.formats.open(provider, provider.endpoints.first().baseUrl)
    }
    Column(
        modifier = modifier.fillMaxSize().background(LemmaTheme.colors.surfaceLow).pageInsets()
    ) {
        LemmaTopBar(title = stringResource(R.string.settings_ai_providers), onBack = onBack) {
            LemmaIconButton(
                icon = R.drawable.icon_plus,
                contentDescription = stringResource(R.string.provider_new_provider),
                onClick = onNew,
            )
        }
        Column(
            modifier =
                Modifier.fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .navigationBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 8.dp)
        ) {
            LemmaTextField(
                value = viewModel.query,
                onValueChange = { viewModel.query = it },
                placeholder = stringResource(R.string.provider_search_placeholder),
                modifier = Modifier.settingsCard().padding(8.dp),
                leadingIcon = R.drawable.icon_search,
            )
            Spacer(modifier = Modifier.height(20.dp))
            when (val state = viewModel.state) {
                is ProviderListState.Error ->
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        FailureNoticeText(state.notice, centered = true)
                        LemmaButton(
                            text = stringResource(R.string.common_retry),
                            onClick = viewModel::retry,
                        )
                    }
                is ProviderListState.Ready ->
                    if (state.providers.isEmpty()) {
                        Text(
                            text = stringResource(R.string.provider_empty_list),
                            style = LemmaTheme.typography.body,
                            color = LemmaTheme.colors.textSecondary,
                            modifier = Modifier.align(Alignment.CenterHorizontally),
                        )
                    } else {
                        val (predefined, custom) = viewModel.matches.partition { it.builtin }
                        ProviderGroup(
                            label = stringResource(R.string.provider_predefined_group),
                            providers = predefined,
                            collapsed = collapsed,
                            onToggle = toggle,
                            onOpen = onOpen,
                            onAddFormat = addFormat,
                        )
                        if (predefined.isNotEmpty() && custom.isNotEmpty()) {
                            Spacer(modifier = Modifier.height(24.dp))
                        }
                        ProviderGroup(
                            label = stringResource(R.string.provider_custom_group),
                            providers = custom,
                            collapsed = collapsed,
                            onToggle = toggle,
                            onOpen = onOpen,
                            onAddFormat = addFormat,
                        )
                    }
                ProviderListState.Loading ->
                    CircularProgressIndicator(
                        color = LemmaTheme.colors.brand,
                        modifier = Modifier.size(24.dp).align(Alignment.CenterHorizontally),
                    )
            }
        }
    }
    AddFormatSheet(addition = viewModel.formats, onOpenEndpoint = onOpen)
}

/** The cards of [providers], each expanded unless its ID is in [collapsed]. */
@Composable
private fun ProviderGroup(
    label: String,
    providers: List<Provider>,
    collapsed: List<String>,
    onToggle: (String) -> Unit,
    onOpen: (String) -> Unit,
    onAddFormat: (Provider) -> Unit,
) {
    if (providers.isEmpty()) return
    LemmaSettingsGroup(label = label) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            providers.forEach { provider ->
                key(provider.id) {
                    ProviderCard(
                        provider = provider,
                        expanded = provider.id !in collapsed,
                        onToggle = { onToggle(provider.id) },
                        onOpenEndpoint = onOpen,
                        onAddFormat = { onAddFormat(provider) },
                    )
                }
            }
        }
    }
}
