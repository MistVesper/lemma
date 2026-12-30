package io.github.mistvesper.lemma.ui.agent

import androidx.annotation.DrawableRes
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
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.surface.SurfaceStatus
import io.github.mistvesper.lemma.theme.LemmaTheme

/**
 * A composer section with a button that names the [directories] and opens them, and one that sums
 * up the usage of the session with [status] and opens its details; the button of unknown
 * directories or of a usage without a text is left out.
 */
@Composable
internal fun SessionInfoRow(
    directories: BoundDirectories,
    status: SurfaceStatus?,
    contextWindow: Long?,
    onOpenDirectories: () -> Unit,
    onOpenUsage: () -> Unit,
) {
    val usage = status?.let { usageSummary(it, contextWindow) }
    if (directories == BoundDirectories.Unknown && usage == null) return
    ComposerSection {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(modifier = Modifier.weight(1f)) {
                when (directories) {
                    BoundDirectories.Unknown -> Unit
                    is BoundDirectories.Known ->
                        InfoButton(
                            text = directoriesText(directories.paths),
                            icon = R.drawable.icon_folder,
                            clickLabel = stringResource(R.string.session_choose_other_directory),
                            onClick = onOpenDirectories,
                        )
                }
            }
            usage?.let {
                InfoButton(
                    text = it,
                    icon = null,
                    clickLabel = stringResource(R.string.session_usage_title),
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
        0 -> stringResource(R.string.sidebar_default_workspace)
        1 -> directoryName(directories.single())
        else ->
            pluralStringResource(
                R.plurals.session_directory_count,
                directories.size,
                directories.size,
            )
    }

@Composable
private fun InfoButton(
    text: String,
    @DrawableRes icon: Int?,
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
                tint = LemmaTheme.colors.textSecondary,
                modifier = Modifier.size(14.dp),
            )
        }
        Text(
            text = text,
            style = LemmaTheme.typography.caption,
            color = LemmaTheme.colors.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
