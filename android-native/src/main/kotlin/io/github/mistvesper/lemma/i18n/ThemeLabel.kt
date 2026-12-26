package io.github.mistvesper.lemma.i18n

import androidx.annotation.StringRes
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.data.ThemePreference

/** The name of this theme choice. */
@get:StringRes
internal val ThemePreference.label: Int
    get() =
        when (this) {
            ThemePreference.System -> R.string.theme_system
            ThemePreference.Light -> R.string.theme_light
            ThemePreference.Dark -> R.string.theme_dark
        }
