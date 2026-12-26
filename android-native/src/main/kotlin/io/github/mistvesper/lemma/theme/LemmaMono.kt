package io.github.mistvesper.lemma.theme

import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import io.github.mistvesper.lemma.R

/** Maple Mono, bundled so that code stays fixed-width whichever font the device substitutes. */
val LemmaMonoFontFamily =
    FontFamily(
        Font(R.font.maple_mono_regular, FontWeight.Normal),
        Font(R.font.maple_mono_semibold, FontWeight.SemiBold),
    )
