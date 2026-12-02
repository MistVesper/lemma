package io.github.mistvesper.lemma.ui.components

import androidx.compose.ui.graphics.Color
import io.github.mistvesper.lemma.theme.LemmaColorScheme

private const val DESTRUCTIVE_SUBTLE_ALPHA = 0.14f

enum class LemmaButtonVariant {
    Primary,
    Secondary,
    Destructive;

    /** The fill of a button of this variant in [colors]. */
    fun background(colors: LemmaColorScheme): Color =
        when (this) {
            Primary -> colors.primary
            Secondary -> colors.surface
            Destructive -> colors.destructive.copy(alpha = DESTRUCTIVE_SUBTLE_ALPHA)
        }

    /** The text and icon color of a button of this variant in [colors]. */
    fun content(colors: LemmaColorScheme): Color =
        when (this) {
            Primary -> colors.primaryForeground
            Secondary -> colors.foreground
            Destructive -> colors.destructive
        }
}
