package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.i18n.FailureNotice
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.common_retry
import org.jetbrains.compose.resources.stringResource

/** Why the content of a page could not be loaded, with a button that tries again. */
@Composable
internal fun LoadFailure(
    notice: FailureNotice,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            FailureNoticeText(notice)
            LemmaButton(text = stringResource(Res.string.common_retry), onClick = onRetry)
        }
    }
}
