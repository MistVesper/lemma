package io.github.mistvesper.lemma.data

import com.russhwolf.settings.Settings
import io.github.mistvesper.lemma.surface.ModelChoice
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

private const val KEY_DEFAULT_PROVIDER_ID = "lemma_default_provider_id"
private const val KEY_DEFAULT_MODEL = "lemma_default_model"
private const val KEY_THEME = "lemma_theme"
private const val KEY_LANGUAGE = "lemma_language"

/** The stored appearance and default model for the whole process. */
class SettingsRepository(private val settings: Settings) {
    private val _theme =
        MutableStateFlow(
            settings.getStringOrNull(KEY_THEME)?.let { name ->
                ThemePreference.entries.firstOrNull { it.name == name }
            } ?: ThemePreference.System
        )
    private val _language =
        MutableStateFlow(
            settings.getStringOrNull(KEY_LANGUAGE)?.let { name ->
                LanguagePreference.entries.firstOrNull { it.name == name }
            } ?: LanguagePreference.System
        )

    val theme: StateFlow<ThemePreference> = _theme.asStateFlow()

    val language: StateFlow<LanguagePreference> = _language.asStateFlow()

    fun setTheme(preference: ThemePreference) {
        settings.putString(KEY_THEME, preference.name)
        _theme.value = preference
    }

    fun setLanguage(preference: LanguagePreference) {
        settings.putString(KEY_LANGUAGE, preference.name)
        _language.value = preference
    }

    fun getModelChoice(): ModelChoice? {
        val providerId = settings.getStringOrNull(KEY_DEFAULT_PROVIDER_ID) ?: return null
        return ModelChoice(providerId, settings.getString(KEY_DEFAULT_MODEL, ""))
    }

    fun setModelChoice(choice: ModelChoice) {
        settings.putString(KEY_DEFAULT_PROVIDER_ID, choice.providerId)
        settings.putString(KEY_DEFAULT_MODEL, choice.model)
    }
}
