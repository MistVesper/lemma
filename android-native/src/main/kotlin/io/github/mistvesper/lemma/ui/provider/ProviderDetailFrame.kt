package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.background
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.navigationevent.NavigationEventInfo
import androidx.navigationevent.compose.NavigationBackHandler
import androidx.navigationevent.compose.rememberNavigationEventState
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaTopBar
import io.github.mistvesper.lemma.ui.components.SaveBar
import io.github.mistvesper.lemma.ui.components.pageInsets

/**
 * The page of one provider titled [title]: [content] scrolls under the top bar with its [actions]
 * and any [error], and while the connection edits are [dirty] a save bar offers [onSave] and
 * [onDiscard]. Leaving the page with unsaved edits asks to discard them first.
 */
@Composable
internal fun ProviderDetailFrame(
    title: String,
    error: FailureNotice?,
    dirty: Boolean,
    saving: Boolean,
    onSave: () -> Unit,
    onDiscard: () -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    actions: @Composable RowScope.() -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    var confirmingDiscard by rememberSaveable { mutableStateOf(false) }

    NavigationBackHandler(
        state = rememberNavigationEventState(NavigationEventInfo.None),
        isBackEnabled = dirty,
        onBackCompleted = { confirmingDiscard = true },
    )

    Column(
        modifier = modifier.fillMaxSize().background(LemmaTheme.colors.surfaceLow).pageInsets()
    ) {
        LemmaTopBar(
            title = title,
            onBack = { if (dirty) confirmingDiscard = true else onBack() },
            actions = actions,
        )
        FailureNoticeText(error, modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp))
        Column(
            modifier =
                Modifier.weight(1f)
                    .verticalScroll(rememberScrollState())
                    .then(if (dirty) Modifier else Modifier.navigationBarsPadding())
                    .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(24.dp),
            content = content,
        )
        if (dirty) {
            SaveBar(
                message = stringResource(R.string.provider_unsaved_changes),
                busy = saving,
                onSave = onSave,
                onCancel = onDiscard,
                modifier = Modifier.navigationBarsPadding(),
            )
        }
    }

    ProviderDiscardDialog(
        open = confirmingDiscard,
        onDiscard = {
            confirmingDiscard = false
            onDiscard()
            onBack()
        },
        onDismiss = { confirmingDiscard = false },
    )
}
