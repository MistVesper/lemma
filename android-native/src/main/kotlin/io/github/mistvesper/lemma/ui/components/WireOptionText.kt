package io.github.mistvesper.lemma.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import io.github.mistvesper.lemma.i18n.modelFeatureOptionLabel
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme

/**
 * The name of value [wire] of parameter [paramKey] before the muted value itself, which stands
 * alone when it has no name or the two differ only in case.
 */
@Composable
@ReadOnlyComposable
internal fun wireOptionText(paramKey: String, wire: String): AnnotatedString {
    val label = modelFeatureOptionLabel(paramKey, wire)?.let { stringResource(it) }
    val mono = SpanStyle(fontFamily = LemmaMonoFontFamily)
    val muted = LemmaTheme.colors.textSecondary
    val mutedSize = LemmaTheme.typography.caption.fontSize
    return buildAnnotatedString {
        if (label == null || label.equals(wire, ignoreCase = true)) {
            withStyle(mono) { append(wire) }
        } else {
            append(label)
            append(" ")
            withStyle(mono.copy(color = muted, fontSize = mutedSize)) { append(wire) }
        }
    }
}
