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
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.ui.components.AutoSave
import io.github.mistvesper.lemma.ui.components.AutoSavePage
import io.github.mistvesper.lemma.ui.components.FailureNoticeText

/**
 * The page of a provider named [title] at its endpoint [subtitle], whose edits save themselves
 * through [autoSave]: [content] scrolls under the top bar with its [actions] and the [errors] of
 * requests.
 */
@Composable
internal fun ProviderDetailFrame(
    title: String,
    subtitle: String,
    autoSave: AutoSave,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    errors: List<FailureNotice> = emptyList(),
    actions: @Composable RowScope.() -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    AutoSavePage(
        title = title,
        autoSave = autoSave,
        onBack = onBack,
        modifier = modifier,
        subtitle = subtitle,
        actions = actions,
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            errors.forEach { error ->
                FailureNoticeText(
                    error,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                )
            }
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
