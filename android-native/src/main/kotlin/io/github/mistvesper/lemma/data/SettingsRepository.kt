package io.github.mistvesper.lemma.data

import android.content.SharedPreferences
import androidx.core.content.edit
import io.github.mistvesper.lemma.surface.ModelChoice
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

private const val KEY_DEFAULT_PROVIDER_ID = "lemma_default_provider_id"
private const val KEY_DEFAULT_MODEL = "lemma_default_model"
private const val KEY_THEME = "lemma_theme"
private const val KEY_LANGUAGE = "lemma_language"
private const val KEY_OPEN_SESSION_ID = "lemma_open_session_id"

/** The stored appearance, default model, and open session for the whole process. */
class SettingsRepository(private val preferences: SharedPreferences) {
    private val _theme =
        MutableStateFlow(
            preferences.getString(KEY_THEME, null)?.let { name ->
                ThemePreference.entries.firstOrNull { it.name == name }
            } ?: ThemePreference.System
        )
    private val _language =
        MutableStateFlow(
            preferences.getString(KEY_LANGUAGE, null)?.let { name ->
                LanguagePreference.entries.firstOrNull { it.name == name }
            } ?: LanguagePreference.System
        )

    val theme: StateFlow<ThemePreference> = _theme.asStateFlow()

    val language: StateFlow<LanguagePreference> = _language.asStateFlow()

    fun setTheme(preference: ThemePreference) {
        preferences.edit { putString(KEY_THEME, preference.name) }
        _theme.value = preference
    }

    fun setLanguage(preference: LanguagePreference) {
        preferences.edit { putString(KEY_LANGUAGE, preference.name) }
        _language.value = preference
    }

    fun getModelChoice(): ModelChoice? {
        val providerId = preferences.getString(KEY_DEFAULT_PROVIDER_ID, null) ?: return null
        return ModelChoice(providerId, preferences.getString(KEY_DEFAULT_MODEL, null).orEmpty())
    }

    fun setModelChoice(choice: ModelChoice) {
        preferences.edit {
            putString(KEY_DEFAULT_PROVIDER_ID, choice.providerId)
            putString(KEY_DEFAULT_MODEL, choice.model)
        }
    }

    /** Returns the session the app last had open, or null for a session not created yet. */
    fun getOpenSessionId(): String? = preferences.getString(KEY_OPEN_SESSION_ID, null)

    fun setOpenSessionId(id: String?) {
        preferences.edit { putString(KEY_OPEN_SESSION_ID, id) }
    }
}
