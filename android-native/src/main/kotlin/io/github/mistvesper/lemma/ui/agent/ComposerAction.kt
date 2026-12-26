package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme

/**
 * A compact text button inside a composer section, filled when [primary]; a [text] wider than the
 * button ends in an ellipsis.
 */
@Composable
internal fun ComposerAction(
    text: String,
    primary: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Text(
        text = text,
        style =
            if (primary) {
                LemmaTheme.typography.small.copy(fontWeight = FontWeight.Medium)
            } else {
                LemmaTheme.typography.small
            },
        color = LemmaTheme.colors.text,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier =
            modifier
                .minimumInteractiveComponentSize()
                .clip(LemmaTheme.shapes.sm)
                .then(
                    if (primary) {
                        Modifier.background(LemmaTheme.colors.surfaceHigh)
                            .border(1.dp, LemmaTheme.colors.outline, LemmaTheme.shapes.sm)
                    } else {
                        Modifier
                    }
                )
                .clickable(role = Role.Button, onClick = onClick)
                .padding(horizontal = 8.dp, vertical = 4.dp),
    )
}
