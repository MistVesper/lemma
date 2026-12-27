package io.github.mistvesper.lemma.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf

private const val SELECTION_ALPHA = 0.2f

private val TYPOGRAPHY = LemmaTypography()
private val SHAPES = LemmaShapes()
private val LIGHT_MATERIAL_COLORS = materialColorScheme(LightLemmaColorScheme)
private val DARK_MATERIAL_COLORS = materialColorScheme(DarkLemmaColorScheme)
private val MATERIAL_TYPOGRAPHY = materialTypography(TYPOGRAPHY)
private val MATERIAL_SHAPES = materialShapes(SHAPES)

val LocalLemmaColors = staticCompositionLocalOf { LightLemmaColorScheme }
val LocalLemmaTypography = staticCompositionLocalOf { LemmaTypography() }
val LocalLemmaShapes = staticCompositionLocalOf { LemmaShapes() }

/** The opacity of a disabled control, matching the web's `disabled:opacity-50`. */
const val DISABLED_ALPHA = 0.5f

object LemmaTheme {
    val colors: LemmaColorScheme
        @Composable @ReadOnlyComposable get() = LocalLemmaColors.current

    val typography: LemmaTypography
        @Composable @ReadOnlyComposable get() = LocalLemmaTypography.current

    val shapes: LemmaShapes
        @Composable @ReadOnlyComposable get() = LocalLemmaShapes.current
}

/** Provides the Lemma tokens and the Material theme derived from them to [content]. */
@Composable
fun LemmaTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    val colors = if (darkTheme) DarkLemmaColorScheme else LightLemmaColorScheme
    MaterialExpressiveTheme(
        colorScheme = if (darkTheme) DARK_MATERIAL_COLORS else LIGHT_MATERIAL_COLORS,
        motionScheme = MotionScheme.expressive(),
        shapes = MATERIAL_SHAPES,
        typography = MATERIAL_TYPOGRAPHY,
    ) {
        CompositionLocalProvider(
            LocalLemmaColors provides colors,
            LocalLemmaTypography provides TYPOGRAPHY,
            LocalLemmaShapes provides SHAPES,
            LocalContentColor provides colors.text,
            LocalTextSelectionColors provides
                TextSelectionColors(
                    handleColor = colors.primary,
                    backgroundColor = colors.primary.copy(alpha = SELECTION_ALPHA),
                ),
            content = content,
        )
    }
}
