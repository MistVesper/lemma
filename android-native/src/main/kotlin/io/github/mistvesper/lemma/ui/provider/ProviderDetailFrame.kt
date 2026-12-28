package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.ui.components.AutoSave
import io.github.mistvesper.lemma.ui.components.AutoSavePage
import io.github.mistvesper.lemma.ui.components.FailureNoticeText

/**
 * The page of one provider titled [title], whose edits save themselves through [autoSave]:
 * [content] scrolls under the top bar with its [actions] and any [error] of a request.
 */
@Composable
internal fun ProviderDetailFrame(
    title: String,
    autoSave: AutoSave,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    error: FailureNotice? = null,
    actions: @Composable RowScope.() -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    AutoSavePage(
        title = title,
        autoSave = autoSave,
        discardDescription = stringResource(R.string.provider_discard_desc),
        onBack = onBack,
        modifier = modifier,
        actions = actions,
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            FailureNoticeText(
                error,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
            )
            Column(
                modifier =
                    Modifier.weight(1f)
                        .verticalScroll(rememberScrollState())
                        .navigationBarsPadding()
                        .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(24.dp),
                content = content,
            )
        }
    }
}
