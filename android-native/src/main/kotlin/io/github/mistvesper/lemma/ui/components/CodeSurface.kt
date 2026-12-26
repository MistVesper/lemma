package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme

/** The outlined box that holds code or command output wherever it shows. */
@Composable
@ReadOnlyComposable
internal fun Modifier.codeSurface(): Modifier =
    clip(LemmaTheme.shapes.md)
        .background(LemmaTheme.colors.surface)
        .border(1.dp, LemmaTheme.colors.border, LemmaTheme.shapes.md)
