package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import io.github.mistvesper.lemma.theme.LemmaTheme

/** The borderless card that keeps fields and controls off the `surface-low` settings page. */
@Composable
@ReadOnlyComposable
internal fun Modifier.settingsCard(): Modifier =
    clip(LemmaTheme.shapes.xl).background(LemmaTheme.colors.surface)
