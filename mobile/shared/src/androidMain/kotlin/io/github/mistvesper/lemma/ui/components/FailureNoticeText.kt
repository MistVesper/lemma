package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.Row
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.theme.LemmaTheme
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.common_copy_details
import org.jetbrains.compose.resources.stringResource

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
 * The text of [notice] in the destructive color with a copy button beside it whenever [notice]
 * carries a detail; nothing when [notice] is null.
 */
@Composable
internal fun FailureNoticeText(notice: FailureNotice?, modifier: Modifier = Modifier) {
    if (notice == null) return
    Row(modifier = modifier, verticalAlignment = Alignment.CenterVertically) {
        ErrorLine(notice.text, modifier = Modifier.weight(1f))
        if (notice.detail.isNotEmpty()) {
            LemmaCopyButton(
                text = notice.detail,
                label = stringResource(Res.string.common_copy_details),
            )
        }
    }
}
