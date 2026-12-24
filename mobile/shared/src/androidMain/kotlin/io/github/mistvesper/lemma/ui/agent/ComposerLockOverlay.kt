package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaSpinner
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.session_observing_hint_touch
import lemma.mobile.shared.generated.resources.session_taking_control
import org.jetbrains.compose.resources.stringResource

/**
 * The layer over the composer of a session this client does not control: a tap anywhere calls
 * [onTakeControl], and a pill at the bottom says so, or spins while [takingControl].
 */
@Composable
internal fun ComposerLockOverlay(
    takingControl: Boolean,
    onTakeControl: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier =
            modifier.clickable(role = Role.Button, onClick = onTakeControl).padding(bottom = 8.dp),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Row(
            modifier =
                Modifier.background(LemmaTheme.colors.surface, CircleShape)
                    .border(1.dp, LemmaTheme.colors.border, CircleShape)
                    .padding(horizontal = 10.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (takingControl) {
                LemmaSpinner()
            } else {
                Box(
                    modifier =
                        Modifier.size(6.dp)
                            .background(LemmaTheme.colors.subtleForeground, CircleShape)
                )
            }
            Text(
                text =
                    stringResource(
                        if (takingControl) {
                            Res.string.session_taking_control
                        } else {
                            Res.string.session_observing_hint_touch
                        }
                    ),
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.mutedForeground,
            )
        }
    }
}
