package io.github.mistvesper.lemma.theme

import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.junit4.v2.createComposeRule
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class LemmaThemeTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun noMaterialBaselineColorRemains() {
        val shared = setOf(Color.White, Color.Black)
        val baseline =
            listOf(lightColorScheme(), darkColorScheme()).flatMap { it.roles().values } - shared

        for (tokens in listOf(LightLemmaColorScheme, DarkLemmaColorScheme)) {
            val roles = materialColorScheme(tokens).roles()
            assertEquals(48, roles.size)
            assertEquals(emptyMap(), roles.filterValues { it in baseline })
        }
    }

    @Test fun contentAndSelectionTakeTheColorsOfTheLightTheme() = assertProvided(darkTheme = false)

    @Test fun contentAndSelectionTakeTheColorsOfTheDarkTheme() = assertProvided(darkTheme = true)

    private fun assertProvided(darkTheme: Boolean) {
        val tokens = if (darkTheme) DarkLemmaColorScheme else LightLemmaColorScheme
        var content = Color.Unspecified
        var selection: TextSelectionColors? = null
        var primary = Color.Unspecified
        compose.setContent {
            LemmaTheme(darkTheme = darkTheme) {
                content = LocalContentColor.current
                selection = LocalTextSelectionColors.current
                primary = MaterialTheme.colorScheme.primary
            }
        }

        compose.runOnIdle {
            assertEquals(tokens.text, content)
            assertEquals(
                TextSelectionColors(
                    handleColor = tokens.primary,
                    backgroundColor = tokens.primary.copy(alpha = 0.2f),
                ),
                selection,
            )
            assertEquals(tokens.primary, primary)
        }
    }
}

/** The color of every role by its getter name; a [Color] getter returns its packed value. */
private fun ColorScheme.roles(): Map<String, Color> =
    ColorScheme::class
        .java
        .methods
        .filter { it.name.startsWith("get") && it.returnType == Long::class.java }
        .associate { it.name to Color((it.invoke(this) as Long).toULong()) }
