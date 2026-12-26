package io.github.mistvesper.lemma.ui.preferences

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.data.LanguagePreference
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.data.ThemePreference
import io.github.mistvesper.lemma.i18n.label
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaOptionRow
import io.github.mistvesper.lemma.ui.components.LemmaSettingsGroup
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.pageInsets

@Composable
internal fun AppearanceScreen(
    settings: SettingsRepository,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val theme by settings.theme.collectAsState()
    val language by settings.language.collectAsState()
    Column(
        modifier = modifier.fillMaxSize().background(LemmaTheme.colors.surfaceLow).pageInsets()
    ) {
        LemmaTopBar(title = stringResource(R.string.settings_appearance), onBack = onBack)
        Column(
            modifier =
                Modifier.fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .navigationBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 12.dp)
        ) {
            LemmaSettingsGroup(
                label = stringResource(R.string.settings_theme_label),
                description = stringResource(R.string.settings_theme_desc),
            ) {
                LemmaOptionRow(
                    title = stringResource(ThemePreference.Light.label),
                    icon = R.drawable.icon_sun,
                    selected = theme == ThemePreference.Light,
                    onClick = { settings.setTheme(ThemePreference.Light) },
                )
                OptionDivider()
                LemmaOptionRow(
                    title = stringResource(ThemePreference.Dark.label),
                    icon = R.drawable.icon_moon,
                    selected = theme == ThemePreference.Dark,
                    onClick = { settings.setTheme(ThemePreference.Dark) },
                )
                OptionDivider()
                LemmaOptionRow(
                    title = stringResource(ThemePreference.System.label),
                    icon = R.drawable.icon_sun_moon,
                    selected = theme == ThemePreference.System,
                    onClick = { settings.setTheme(ThemePreference.System) },
                )
            }
            Spacer(modifier = Modifier.height(24.dp))
            LemmaSettingsGroup(
                label = stringResource(R.string.settings_language_label),
                description = stringResource(R.string.settings_language_desc),
            ) {
                LemmaOptionRow(
                    title = stringResource(R.string.language_system),
                    selected = language == LanguagePreference.System,
                    onClick = { settings.setLanguage(LanguagePreference.System) },
                )
                OptionDivider()
                LemmaOptionRow(
                    title = stringResource(R.string.language_chinese),
                    selected = language == LanguagePreference.Chinese,
                    onClick = { settings.setLanguage(LanguagePreference.Chinese) },
                )
                OptionDivider()
                LemmaOptionRow(
                    title = stringResource(R.string.language_english),
                    selected = language == LanguagePreference.English,
                    onClick = { settings.setLanguage(LanguagePreference.English) },
                )
            }
        }
    }
}

@Composable
private fun OptionDivider() {
    HorizontalDivider(
        color = LemmaTheme.colors.border,
        thickness = 1.dp,
        modifier = Modifier.padding(start = 16.dp),
    )
}
