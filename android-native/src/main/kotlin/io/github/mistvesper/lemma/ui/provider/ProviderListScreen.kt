package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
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
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderSource
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.rowTitle
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSettingsGroup
import io.github.mistvesper.lemma.ui.components.LemmaTextField
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.ModelBrandIcon
import io.github.mistvesper.lemma.ui.components.pageInsets
import io.github.mistvesper.lemma.ui.components.providerBrand
import io.github.mistvesper.lemma.ui.components.settingsCard
import io.github.mistvesper.lemma.ui.components.settingsRowColors

@Composable
internal fun ProviderListScreen(
    viewModel: ProviderViewModel,
    onBack: () -> Unit,
    onOpen: (String) -> Unit,
    onNew: () -> Unit,
    modifier: Modifier = Modifier,
) {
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
                        val (predefined, custom) =
                            viewModel.matches.partition { it.source == ProviderSource.PREDEFINED }
                        ProviderGroup(
                            label = stringResource(R.string.provider_predefined_group),
                            providers = predefined,
                            onOpen = onOpen,
                        )
                        if (predefined.isNotEmpty() && custom.isNotEmpty()) {
                            Spacer(modifier = Modifier.height(24.dp))
                        }
                        ProviderGroup(
                            label = stringResource(R.string.provider_custom_group),
                            providers = custom,
                            onOpen = onOpen,
                        )
                    }
                else ->
                    CircularProgressIndicator(
                        color = LemmaTheme.colors.brand,
                        modifier = Modifier.size(24.dp).align(Alignment.CenterHorizontally),
                    )
            }
        }
    }
}

@Composable
private fun ProviderGroup(label: String, providers: List<Provider>, onOpen: (String) -> Unit) {
    if (providers.isEmpty()) return
    LemmaSettingsGroup(label = label) {
        providers.forEachIndexed { index, provider ->
            ProviderRow(
                provider = provider,
                index = index,
                count = providers.size,
                onClick = { onOpen(provider.id) },
            )
        }
    }
}

@Composable
private fun ProviderRow(provider: Provider, index: Int, count: Int, onClick: () -> Unit) {
    SegmentedListItem(
        onClick = onClick,
        shapes = ListItemDefaults.segmentedShapes(index = index, count = count),
        modifier = Modifier.fillMaxWidth(),
        leadingContent = {
            ModelBrandIcon(
                brand = providerBrand(provider.identifier, provider.name),
                fallback = provider.name.ifEmpty { provider.identifier },
                size = 24.dp,
            )
        },
        trailingContent = { ProviderStatus(provider.enabled) },
        colors = settingsRowColors(),
    ) {
        Text(
            text = provider.name,
            style = LemmaTheme.typography.rowTitle,
            color = LemmaTheme.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun ProviderStatus(enabled: Boolean) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text =
                stringResource(
                    if (enabled) R.string.provider_status_enabled
                    else R.string.provider_status_disabled
                ),
            style = LemmaTheme.typography.caption,
            color = if (enabled) LemmaTheme.colors.success else LemmaTheme.colors.textTertiary,
            maxLines = 1,
        )
        Icon(
            painter = painterResource(R.drawable.icon_chevron_right),
            contentDescription = null,
            tint = LemmaTheme.colors.textTertiary,
            modifier = Modifier.size(20.dp),
        )
    }
}
