package io.github.mistvesper.lemma.data

import io.github.mistvesper.lemma.surface.ModelChoice
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class SettingsRepositoryTest {

    @Test
    fun appearanceDefaultsToSystemAndFollowsChanges() {
        val preferences = inMemoryPreferences()
        val repo = SettingsRepository(preferences)
        assertEquals(ThemePreference.System, repo.theme.value)
        assertEquals(LanguagePreference.System, repo.language.value)

        repo.setTheme(ThemePreference.Dark)
        repo.setLanguage(LanguagePreference.Chinese)
        assertEquals(ThemePreference.Dark, repo.theme.value)
        assertEquals(LanguagePreference.Chinese, repo.language.value)

        val restored = SettingsRepository(preferences)
        assertEquals(ThemePreference.Dark, restored.theme.value)
        assertEquals(LanguagePreference.Chinese, restored.language.value)

        restored.setTheme(ThemePreference.Light)
        restored.setLanguage(LanguagePreference.English)
        assertEquals(ThemePreference.Light, restored.theme.value)
        assertEquals(LanguagePreference.English, restored.language.value)

        preferences.edit().putString("lemma_theme", "UnknownTheme").apply()
        preferences.edit().putString("lemma_language", "UnknownLanguage").apply()
        val corrupted = SettingsRepository(preferences)
        assertEquals(ThemePreference.System, corrupted.theme.value)
        assertEquals(LanguagePreference.System, corrupted.language.value)
    }

    @Test
    fun storesTheDefaultModel() {
        val preferences = inMemoryPreferences()
        val repo = SettingsRepository(preferences)
        assertNull(repo.getModelChoice())

        preferences.edit().putString("lemma_default_endpoint_id", "openai").apply()
        assertNull(repo.getModelChoice())

        preferences.edit().putString("lemma_default_model", "").apply()
        assertNull(repo.getModelChoice())

        preferences
            .edit()
            .putString("lemma_default_endpoint_id", "")
            .putString("lemma_default_model", "gpt-4o")
            .apply()
        assertNull(repo.getModelChoice())

        repo.setModelChoice(ModelChoice("openai", "gpt-4o"))
        assertEquals(ModelChoice("openai", "gpt-4o"), repo.getModelChoice())
    }

    @Test
    fun storesTheOpenSessionUntilItIsCleared() {
        val preferences = inMemoryPreferences()
        val repo = SettingsRepository(preferences)
        assertNull(repo.getOpenSessionId())

        repo.setOpenSessionId("trip")
        assertEquals("trip", SettingsRepository(preferences).getOpenSessionId())

        repo.setOpenSessionId(null)
        assertNull(SettingsRepository(preferences).getOpenSessionId())
    }
}
