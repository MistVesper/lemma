package io.github.mistvesper.lemma.ui.agent

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.surface.ReplyView
import io.github.mistvesper.lemma.surface.TurnState
import io.github.mistvesper.lemma.surface.TurnView
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlinx.coroutines.launch
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.icon_arrow_down
import lemma.mobile.shared.generated.resources.session_scroll_to_bottom
import org.jetbrains.compose.resources.painterResource
import org.jetbrains.compose.resources.stringResource

/**
 * The shown [turns], oldest first, kept at the newest while the reader stays there. Each turn shows
 * as [MessageRow]s, so a long reply composes only the markdown chunks on screen; an unchanged turn
 * keeps its rows across streaming frames so Compose skips recomposing them.
 */
@Composable
internal fun MessageList(
    turns: List<TurnView>,
    providers: List<Provider>,
    canRegenerate: Boolean,
    onRegenerate: (questionId: String) -> Unit,
    onOpenStep: (stepId: String) -> Unit,
    onOpenCode: (messageId: String, blockIndex: Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (turns.isEmpty()) {
        EmptyState(modifier = modifier.fillMaxSize())
        return
    }
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val atNewest by remember {
        derivedStateOf {
            listState.firstVisibleItemIndex == 0 && listState.firstVisibleItemScrollOffset == 0
        }
    }
    var following by remember { mutableStateOf(true) }
    val rows = turns.flatMap { turn -> key(turn.key) { remember(turn) { messageRows(turn) } } }

    LaunchedEffect(listState) {
        snapshotFlow { listState.isScrollInProgress }
            .collect { scrolling -> following = !scrolling && atNewest }
    }
    LaunchedEffect(turns.last().key) {
        following = true
        listState.scrollToItem(0)
    }
    LaunchedEffect(rows.size, rows.lastOrNull()?.key) {
        if (following) listState.scrollToItem(0)
    }

    Box(modifier = modifier) {
        LazyColumn(
            state = listState,
            reverseLayout = true,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.Top),
        ) {
            items(rows.asReversed(), key = { it.key }) { row ->
                val gap = if (row.startsEntry) Modifier.padding(top = 8.dp) else Modifier
                when (row) {
                    is MessageRow.Question -> UserMessage(row.text, gap)
                    is MessageRow.Steps -> ReplySteps(row, onOpenStep, gap)
                    is MessageRow.Text -> ReplyText(row, onOpenCode, gap)
                    is MessageRow.Outcome -> {
                        val questionId = row.questionId
                        ReplyOutcome(
                            row = row,
                            source = row.reply?.let { messageSource(it, providers) },
                            onRegenerate =
                                if (
                                    canRegenerate &&
                                        questionId != null &&
                                        row.state == TurnState.Done
                                ) {
                                    { onRegenerate(questionId) }
                                } else {
                                    null
                                },
                            modifier = gap,
                        )
                    }
                }
            }
        }
        ScrollToNewestButton(
            visible = !atNewest,
            onClick = { scope.launch { listState.animateScrollToItem(0) } },
            modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = 12.dp),
        )
    }
}

@Composable
private fun ScrollToNewestButton(
    visible: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    AnimatedVisibility(
        visible = visible,
        enter = fadeIn() + scaleIn(initialScale = 0.9f),
        exit = fadeOut() + scaleOut(targetScale = 0.9f),
        modifier = modifier,
    ) {
        IconButton(
            onClick = onClick,
            modifier =
                Modifier.size(40.dp)
                    .shadow(4.dp, CircleShape)
                    .clip(CircleShape)
                    .background(LemmaTheme.colors.surface)
                    .border(1.dp, LemmaTheme.colors.border, CircleShape),
        ) {
            Icon(
                painter = painterResource(Res.drawable.icon_arrow_down),
                contentDescription = stringResource(Res.string.session_scroll_to_bottom),
                tint = LemmaTheme.colors.foreground,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}

/** Who wrote [reply]: the provider's name and the model, or the model alone. */
internal fun messageSource(reply: ReplyView, providers: List<Provider>): String? {
    val model = reply.model?.takeIf { it.isNotEmpty() } ?: return null
    val name = providers.find { it.id == reply.providerId }?.name
    return if (name.isNullOrEmpty()) model else "$name · $model"
}

@Composable
private fun UserMessage(text: String, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier.fillMaxWidth().padding(start = 48.dp),
        contentAlignment = Alignment.CenterEnd,
    ) {
        SelectionContainer {
            Text(
                text = text,
                color = LemmaTheme.colors.foreground,
                style = LemmaTheme.typography.reading,
                modifier =
                    Modifier.clip(LemmaTheme.shapes.lg)
                        .background(LemmaTheme.colors.selected)
                        .padding(horizontal = 14.dp, vertical = 10.dp),
            )
        }
    }
}
