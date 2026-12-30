package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaSpinner

/**
 * The layer over the composer of a session this client does not control: a tap anywhere calls
 * [onTakeControl]. A pill in the place of the send button names that, and it spins and takes no
 * taps while [takingControl].
 */
@Composable
internal fun ComposerLockOverlay(
    takingControl: Boolean,
    onTakeControl: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier =
            modifier
                .clickable(enabled = !takingControl, role = Role.Button, onClick = onTakeControl)
                .padding(end = 8.dp, bottom = 8.dp),
        contentAlignment = Alignment.BottomEnd,
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (takingControl) {
                Pill(color = LemmaTheme.colors.fill) {
                    LemmaSpinner()
                    Text(
                        text = stringResource(R.string.session_taking_control),
                        style = LemmaTheme.typography.small,
                        color = LemmaTheme.colors.text,
                    )
                }
            } else {
                Text(
                    text = stringResource(R.string.session_controlled_elsewhere_hint),
                    style = LemmaTheme.typography.caption,
                    color = LemmaTheme.colors.textSecondary,
                )
                Pill(color = LemmaTheme.colors.primary) {
                    Text(
                        text = stringResource(R.string.session_take_over),
                        style = LemmaTheme.typography.small.copy(fontWeight = FontWeight.Medium),
                        color = LemmaTheme.colors.onPrimary,
                    )
                }
            }
        }
    }
}

@Composable
private fun Pill(color: Color, content: @Composable () -> Unit) {
    Row(
        modifier =
            Modifier.height(32.dp).background(color, CircleShape).padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        content()
    }
}
