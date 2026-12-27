package io.github.mistvesper.lemma.theme

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.text.font.FontWeight

private const val ERROR_CONTAINER_ALPHA = 0.14f

/** Maps every Material color role to a Lemma role, so that no Material baseline color remains. */
internal fun materialColorScheme(colors: LemmaColorScheme): ColorScheme =
    ColorScheme(
        primary = colors.primary,
        onPrimary = colors.onPrimary,
        primaryContainer = colors.selected,
        onPrimaryContainer = colors.text,
        inversePrimary = colors.onPrimary,
        secondary = colors.textSecondary,
        onSecondary = colors.canvas,
        secondaryContainer = colors.fill,
        onSecondaryContainer = colors.text,
        tertiary = colors.brand,
        onTertiary = colors.canvas,
        tertiaryContainer = colors.fill,
        onTertiaryContainer = colors.brand,
        background = colors.canvas,
        onBackground = colors.text,
        surface = colors.surface,
        onSurface = colors.text,
        surfaceVariant = colors.fill,
        onSurfaceVariant = colors.textSecondary,
        surfaceTint = colors.surface,
        inverseSurface = colors.primary,
        inverseOnSurface = colors.onPrimary,
        error = colors.danger,
        onError = colors.canvas,
        errorContainer =
            colors.danger.copy(alpha = ERROR_CONTAINER_ALPHA).compositeOver(colors.surface),
        onErrorContainer = colors.danger,
        outline = colors.outline,
        outlineVariant = colors.border,
        scrim = colors.scrim.copy(alpha = 1f),
        surfaceBright = colors.surface,
        surfaceDim = colors.canvas,
        surfaceContainer = colors.surfaceHigh,
        surfaceContainerHigh = colors.surfaceHigh,
        surfaceContainerHighest = colors.fill,
        surfaceContainerLow = colors.surface,
        surfaceContainerLowest = colors.canvas,
        primaryFixed = colors.selected,
        primaryFixedDim = colors.hover,
        onPrimaryFixed = colors.text,
        onPrimaryFixedVariant = colors.textSecondary,
        secondaryFixed = colors.fill,
        secondaryFixedDim = colors.hover,
        onSecondaryFixed = colors.text,
        onSecondaryFixedVariant = colors.textSecondary,
        tertiaryFixed = colors.fill,
        tertiaryFixedDim = colors.hover,
        onTertiaryFixed = colors.brand,
        onTertiaryFixedVariant = colors.brand,
    )

/** Maps the Material corner scale to the Lemma radius scale. */
internal fun materialShapes(shapes: LemmaShapes): Shapes =
    Shapes(
        extraSmall = shapes.sm,
        small = shapes.md,
        medium = shapes.lg,
        large = shapes.xl,
        extraLarge = shapes.xl,
        largeIncreased = shapes.xl,
        extraLargeIncreased = shapes.xl,
        extraExtraLarge = shapes.xl,
    )

/** Maps the Material type scale to the Lemma type scale, including the emphasized styles. */
internal fun materialTypography(typography: LemmaTypography): Typography {
    val label = typography.body.copy(fontWeight = FontWeight.Medium)
    val smallLabel = typography.caption.copy(fontWeight = FontWeight.Medium)
    return Typography(
        displayLarge = typography.display,
        displayMedium = typography.display,
        displaySmall = typography.display,
        headlineLarge = typography.display,
        headlineMedium = typography.display,
        headlineSmall = typography.display,
        titleLarge = typography.display,
        titleMedium = typography.title,
        titleSmall = typography.title,
        bodyLarge = typography.rowTitle,
        bodyMedium = typography.body,
        bodySmall = typography.small,
        labelLarge = label,
        labelMedium = smallLabel,
        labelSmall = smallLabel,
        displayLargeEmphasized = typography.display,
        displayMediumEmphasized = typography.display,
        displaySmallEmphasized = typography.display,
        headlineLargeEmphasized = typography.display,
        headlineMediumEmphasized = typography.display,
        headlineSmallEmphasized = typography.display,
        titleLargeEmphasized = typography.display,
        titleMediumEmphasized = typography.title,
        titleSmallEmphasized = typography.title,
        bodyLargeEmphasized = typography.rowTitle.copy(fontWeight = FontWeight.Medium),
        bodyMediumEmphasized = label,
        bodySmallEmphasized = typography.small.copy(fontWeight = FontWeight.Medium),
        labelLargeEmphasized = label,
        labelMediumEmphasized = smallLabel,
        labelSmallEmphasized = smallLabel,
    )
}
