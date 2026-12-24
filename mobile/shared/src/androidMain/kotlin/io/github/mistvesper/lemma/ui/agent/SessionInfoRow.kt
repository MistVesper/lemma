package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.surface.SurfaceStatus
import io.github.mistvesper.lemma.theme.LemmaTheme
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.icon_folder
import lemma.mobile.shared.generated.resources.session_choose_other_directory
import lemma.mobile.shared.generated.resources.session_directory_count
import lemma.mobile.shared.generated.resources.session_usage_title
import lemma.mobile.shared.generated.resources.sidebar_default_workspace
import org.jetbrains.compose.resources.DrawableResource
import org.jetbrains.compose.resources.painterResource
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource

/**
 * A composer section with a button that names the [directories] and opens them, and one that sums
 * up the usage of the session with [status] and opens its details; a button without a text to show
 * is left out.
 */
@Composable
internal fun SessionInfoRow(
    directories: List<String>?,
    status: SurfaceStatus?,
    contextWindow: Long?,
    onOpenDirectories: () -> Unit,
    onOpenUsage: () -> Unit,
) {
    val usage = status?.let { usageSummary(it, contextWindow) }
    if (directories == null && usage == null) return
    ComposerSection {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(modifier = Modifier.weight(1f)) {
                directories?.let {
                    InfoButton(
                        text = directoriesText(it),
                        icon = Res.drawable.icon_folder,
                        clickLabel = stringResource(Res.string.session_choose_other_directory),
                        onClick = onOpenDirectories,
                    )
                }
            }
            usage?.let {
                InfoButton(
                    text = it,
                    icon = null,
                    clickLabel = stringResource(Res.string.session_usage_title),
                    onClick = onOpenUsage,
                )
            }
        }
    }
}

/** The name of the only one of [directories], else their count or the default workspace. */
@Composable
private fun directoriesText(directories: List<String>): String =
    when (directories.size) {
        0 -> stringResource(Res.string.sidebar_default_workspace)
        1 -> directoryName(directories.single())
        else ->
            pluralStringResource(
                Res.plurals.session_directory_count,
                directories.size,
                directories.size,
            )
    }

@Composable
private fun InfoButton(
    text: String,
    icon: DrawableResource?,
    clickLabel: String,
    onClick: () -> Unit,
) {
    Row(
        modifier =
            Modifier.clip(LemmaTheme.shapes.sm)
                .clickable(role = Role.Button, onClickLabel = clickLabel, onClick = onClick)
                .padding(6.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        icon?.let {
            Icon(
                painter = painterResource(it),
                contentDescription = null,
                tint = LemmaTheme.colors.mutedForeground,
                modifier = Modifier.size(14.dp),
            )
        }
        Text(
            text = text,
            style = LemmaTheme.typography.caption,
            color = LemmaTheme.colors.mutedForeground,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
