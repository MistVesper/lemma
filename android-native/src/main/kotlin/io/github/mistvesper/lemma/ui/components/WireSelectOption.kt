package io.github.mistvesper.lemma.ui.components

import androidx.compose.ui.text.AnnotatedString

/** One selectable option of [WireValueSelect]. */
internal data class WireSelectOption<T>(val value: T, val label: AnnotatedString)
