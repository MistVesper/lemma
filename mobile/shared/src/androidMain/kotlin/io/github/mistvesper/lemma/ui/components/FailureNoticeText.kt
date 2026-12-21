package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.theme.LemmaTheme
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.common_copy_details
import lemma.mobile.shared.generated.resources.common_hide_details
import lemma.mobile.shared.generated.resources.common_show_details
import org.jetbrains.compose.resources.stringResource

private val DETAIL_HEIGHT = 160.dp

/** [error] in the destructive color, or nothing when it is null. */
@Composable
internal fun ErrorLine(error: UiText?, modifier: Modifier = Modifier) {
    error?.let {
        Text(
            text = it.text(),
            style = LemmaTheme.typography.body,
            color = LemmaTheme.colors.destructive,
            modifier = modifier,
        )
    }
}

/**
 * The text of [notice] in the destructive color, with a copy button and a disclosure beside it
 * whenever [notice] carries a detail; the disclosure shows that detail under the text. Nothing when
 * [notice] is null.
 */
@Composable
internal fun FailureNoticeText(notice: FailureNotice?, modifier: Modifier = Modifier) {
    if (notice == null) return
    var expanded by rememberSaveable(notice.detail) { mutableStateOf(false) }
    Column(modifier = modifier) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            ErrorLine(
                notice.text,
                modifier = Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
            )
            if (notice.detail.isNotEmpty()) {
                LemmaCopyButton(
                    text = notice.detail,
                    label = stringResource(Res.string.common_copy_details),
                )
                DetailToggle(expanded) { expanded = !expanded }
            }
        }
        if (expanded) {
            Text(
                text = notice.detail,
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.subtleForeground,
                modifier =
                    Modifier.heightIn(max = DETAIL_HEIGHT).verticalScroll(rememberScrollState()),
            )
        }
    }
}

@Composable
private fun DetailToggle(expanded: Boolean, onToggle: () -> Unit) {
    val label =
        stringResource(
            if (expanded) Res.string.common_hide_details else Res.string.common_show_details
        )
    Box(
        modifier =
            Modifier.size(48.dp).lemmaDisclosure(expanded, onToggle).semantics {
                contentDescription = label
            },
        contentAlignment = Alignment.Center,
    ) {
        LemmaDisclosureChevron(expanded)
    }
}
