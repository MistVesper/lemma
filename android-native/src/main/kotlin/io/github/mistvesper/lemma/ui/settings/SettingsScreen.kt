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
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaSettingsGroup
import io.github.mistvesper.lemma.ui.components.LemmaSettingsRow
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.pageInsets

@Composable
internal fun SettingsScreen(
    onAppearance: () -> Unit,
    onProviders: () -> Unit,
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
                    onClick = onAppearance,
                )
            }
            Spacer(modifier = Modifier.height(24.dp))
            LemmaSettingsGroup(label = stringResource(R.string.settings_group_agent)) {
                LemmaSettingsRow(
                    icon = R.drawable.icon_bot,
                    title = stringResource(R.string.settings_ai_providers),
                    onClick = onProviders,
                )
                LemmaSettingsRow(
                    icon = R.drawable.icon_search,
                    title = stringResource(R.string.settings_web),
                    onClick = onWebProviders,
                )
                LemmaSettingsRow(
                    icon = R.drawable.icon_terminal,
                    title = stringResource(R.string.settings_environment),
                    onClick = onEnvironment,
                )
            }
        }
    }
}
