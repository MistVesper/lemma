package io.github.mistvesper.lemma.theme

import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.sp

/** The name of a settings row: the reading size with the line height of a short label. */
val LemmaTypography.rowTitle: TextStyle
    get() = reading.copy(lineHeight = 22.sp)
