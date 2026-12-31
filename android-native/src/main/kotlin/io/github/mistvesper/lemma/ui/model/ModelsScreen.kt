package io.github.mistvesper.lemma.ui.model

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureSnackbar
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaSettingsGroup
import io.github.mistvesper.lemma.ui.components.LemmaSettingsRow
import io.github.mistvesper.lemma.ui.components.LemmaSnackbarHost
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.LoadFailure
import io.github.mistvesper.lemma.ui.components.distinguishingFormat
import io.github.mistvesper.lemma.ui.components.modelOffers
import io.github.mistvesper.lemma.ui.components.pageInsets
import io.github.mistvesper.lemma.ui.components.settingsCard
import io.github.mistvesper.lemma.ui.components.shortLabel

/** Models settings screen configuring the engine-persisted default model for new sessions. */
@Composable
internal fun ModelsScreen(
    viewModel: ModelsViewModel,
    onManageProviders: () -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val snackbar = remember { SnackbarHostState() }
    var sheetOpen by rememberSaveable { mutableStateOf(false) }

    LifecycleEventEffect(Lifecycle.Event.ON_PAUSE) { viewModel.markStale() }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { viewModel.refreshIfStale() }
    FailureSnackbar(viewModel.error, snackbar, viewModel::dismissError)

    Box(modifier = modifier.fillMaxSize().background(LemmaTheme.colors.surfaceLow).pageInsets()) {
        Column(modifier = Modifier.fillMaxSize()) {
            LemmaTopBar(title = stringResource(R.string.settings_models), onBack = onBack)
            when (val state = viewModel.state) {
                ModelsState.Loading ->
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator(
                            color = LemmaTheme.colors.brand,
                            modifier = Modifier.size(24.dp),
                        )
                    }
                is ModelsState.Error ->
                    LoadFailure(
                        notice = state.notice,
                        onRetry = viewModel::retry,
                        modifier = Modifier.padding(24.dp),
                    )
                is ModelsState.Ready -> {
                    ModelsReadyContent(
                        state = state,
                        onOpenPicker = { if (!state.saving) sheetOpen = true },
                        onManageProviders = onManageProviders,
                    )
                    if (sheetOpen) {
                        DefaultModelSheet(
                            providers = state.providers,
                            selection = state.defaultModel,
                            onSelect = { next ->
                                sheetOpen = false
                                viewModel.selectDefault(next)
                            },
                            onManageProviders = {
                                sheetOpen = false
                                onManageProviders()
                            },
                            onDismiss = { sheetOpen = false },
                        )
                    }
                }
            }
        }
        LemmaSnackbarHost(
            snackbar = snackbar,
            contentColor = LemmaTheme.colors.danger,
            modifier = Modifier.align(Alignment.BottomCenter).navigationBarsPadding(),
        )
    }
}

@Composable
private fun ModelsReadyContent(
    state: ModelsState.Ready,
    onOpenPicker: () -> Unit,
    onManageProviders: () -> Unit,
) {
    val offers = remember(state.providers) { state.providers.modelOffers() }
    val defaultModel = state.defaultModel
    val offeredModel = defaultModel?.let { choice ->
        offers.find { it.endpoint.id == choice.endpointId }?.models?.find { it.id == choice.model }
    }
    val isUnavailable = defaultModel != null && offeredModel == null

    Column(
        modifier =
            Modifier.fillMaxSize()
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        LemmaSettingsGroup(
            label = stringResource(R.string.settings_default_model_label),
            description = stringResource(R.string.settings_default_model_desc),
        ) {
            if (offers.isEmpty() && defaultModel == null) {
                EmptyModelsCard(onManageProviders = onManageProviders)
            } else {
                val value =
                    defaultModelValue(
                        state = state,
                        defaultModel = defaultModel,
                        offeredName = offeredModel?.name,
                    )
                LemmaSettingsRow(
                    icon = R.drawable.icon_cpu,
                    title = stringResource(R.string.settings_default_model_label),
                    index = 0,
                    count = 1,
                    onClick = onOpenPicker,
                    value = value,
                )
            }
        }
        if (isUnavailable) {
            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text =
                    stringResource(
                        R.string.settings_default_model_unavailable_warning,
                        "${defaultModel.model} (${defaultModel.endpointId})",
                    ),
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.warning,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
            if (offers.isEmpty()) {
                Spacer(modifier = Modifier.height(12.dp))
                EmptyModelsCard(onManageProviders = onManageProviders)
            }
        }
    }
}

@Composable
private fun defaultModelValue(
    state: ModelsState.Ready,
    defaultModel: ModelChoice?,
    offeredName: String?,
): String {
    if (defaultModel == null) {
        return stringResource(R.string.settings_default_model_automatic)
    }
    if (offeredName == null) {
        return defaultModel.model
    }
    val format = state.providers.distinguishingFormat(defaultModel)?.shortLabel()
    return if (format != null) "$offeredName · $format" else offeredName
}

@Composable
private fun EmptyModelsCard(onManageProviders: () -> Unit) {
    Column(
        modifier = Modifier.fillMaxWidth().settingsCard().padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = stringResource(R.string.session_no_enabled_models),
            style = LemmaTheme.typography.body,
            color = LemmaTheme.colors.textSecondary,
        )
        LemmaButton(
            text = stringResource(R.string.session_manage_providers),
            onClick = onManageProviders,
            modifier = Modifier.fillMaxWidth(),
            variant = LemmaButtonVariant.Secondary,
        )
    }
}
