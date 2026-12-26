package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaIconButton

/**
 * The session's [title] between the button that opens the session list and, when an open session
 * sets them, the pill that opens the session tree and the button that starts a new session.
 */
@Composable
internal fun SessionTopBar(
    title: String,
    onOpenDrawer: () -> Unit,
    onOpenTree: (() -> Unit)?,
    onNewSession: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .height(48.dp)
                .padding(end = if (onNewSession == null) 8.dp else 0.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        LemmaIconButton(
            icon = R.drawable.icon_menu,
            contentDescription = stringResource(R.string.session_show_list),
            onClick = onOpenDrawer,
        )
        Text(
            text = title,
            style = LemmaTheme.typography.title,
            color = LemmaTheme.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).semantics { heading() },
        )
        onOpenTree?.let {
            Text(
                text = stringResource(R.string.session_tree_title),
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.textSecondary,
                maxLines = 1,
                modifier =
                    Modifier.minimumInteractiveComponentSize()
                        .clip(LemmaTheme.shapes.sm)
                        .clickable(role = Role.Button, onClick = it)
                        .padding(horizontal = 8.dp, vertical = 4.dp),
            )
        }
        onNewSession?.let {
            LemmaIconButton(
                icon = R.drawable.icon_message_circle_plus,
                contentDescription = stringResource(R.string.sidebar_new_session),
                onClick = it,
                tint = LemmaTheme.colors.textSecondary,
            )
        }
    }
}
