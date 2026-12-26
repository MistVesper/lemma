package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme

private val CARD_SHAPE = RoundedCornerShape(16.dp)

/** The outlined card that groups settings rows on a page. */
@Composable
@ReadOnlyComposable
internal fun Modifier.settingsCard(): Modifier =
    clip(CARD_SHAPE)
        .background(LemmaTheme.colors.surface)
        .border(1.dp, LemmaTheme.colors.border, CARD_SHAPE)
