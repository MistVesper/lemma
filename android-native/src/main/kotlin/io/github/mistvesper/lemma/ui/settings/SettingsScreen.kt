package io.github.mistvesper.lemma.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.data.ThemePreference
import io.github.mistvesper.lemma.i18n.label
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaSettingsGroup
import io.github.mistvesper.lemma.ui.components.LemmaSettingsRow
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.pageInsets

/** The settings pages by group, with the [theme] in use on the row that changes it. */
@Composable
internal fun SettingsScreen(
    theme: ThemePreference,
    onAppearance: () -> Unit,
    onProviders: () -> Unit,
    onModels: () -> Unit,
    onWebProviders: () -> Unit,
    onEnvironment: () -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.fillMaxSize().background(LemmaTheme.colors.surfaceLow).pageInsets()
    ) {
        LemmaTopBar(title = stringResource(R.string.common_settings), onBack = onBack)
        Column(
            modifier =
                Modifier.fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .navigationBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 12.dp)
        ) {
            LemmaSettingsGroup(label = stringResource(R.string.settings_group_general)) {
                LemmaSettingsRow(
                    icon = R.drawable.icon_palette,
                    title = stringResource(R.string.settings_appearance),
                    index = 0,
                    count = 1,
                    onClick = onAppearance,
                    value = stringResource(theme.label),
                )
            }
            Spacer(modifier = Modifier.height(24.dp))
            LemmaSettingsGroup(label = stringResource(R.string.settings_group_agent)) {
                LemmaSettingsRow(
                    icon = R.drawable.icon_bot,
                    title = stringResource(R.string.settings_ai_providers),
                    index = 0,
                    count = 4,
                    onClick = onProviders,
                )
                LemmaSettingsRow(
                    icon = R.drawable.icon_cpu,
                    title = stringResource(R.string.settings_models),
                    index = 1,
                    count = 4,
                    onClick = onModels,
                )
                LemmaSettingsRow(
                    icon = R.drawable.icon_search,
                    title = stringResource(R.string.settings_web),
                    index = 2,
                    count = 4,
                    onClick = onWebProviders,
                )
                LemmaSettingsRow(
                    icon = R.drawable.icon_terminal,
                    title = stringResource(R.string.settings_environment),
                    index = 3,
                    count = 4,
                    onClick = onEnvironment,
                )
            }
        }
    }
}
