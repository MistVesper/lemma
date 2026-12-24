package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.session_usage_title
import org.jetbrains.compose.resources.stringResource

/** A composer section with a button that shows [usage] and opens its details. */
@Composable
internal fun SessionInfoRow(usage: String, onOpenUsage: () -> Unit) {
    ComposerSection {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 2.dp),
            horizontalArrangement = Arrangement.End,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            InfoButton(
                text = usage,
                clickLabel = stringResource(Res.string.session_usage_title),
                onClick = onOpenUsage,
            )
        }
    }
}

@Composable
private fun InfoButton(
    text: String,
    clickLabel: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        style = LemmaTheme.typography.caption,
        color = LemmaTheme.colors.mutedForeground,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier =
            modifier
                .clip(LemmaTheme.shapes.sm)
                .clickable(role = Role.Button, onClickLabel = clickLabel, onClick = onClick)
                .padding(horizontal = 6.dp, vertical = 6.dp),
    )
}
