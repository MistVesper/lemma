package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.rowTitle

/**
 * The row at [index] of the [count] rows in its group, which opens the settings page [title], with
 * their current [value] when set.
 */
@Composable
fun LemmaSettingsRow(
    @DrawableRes icon: Int,
    title: String,
    index: Int,
    count: Int,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    value: String? = null,
) {
    SegmentedListItem(
        onClick = onClick,
        shapes = ListItemDefaults.segmentedShapes(index = index, count = count),
        modifier = modifier.fillMaxWidth(),
        leadingContent = {
            Icon(
                painter = painterResource(icon),
                contentDescription = null,
                tint = LemmaTheme.colors.textSecondary,
                modifier = Modifier.size(22.dp),
            )
        },
        trailingContent = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                value?.let {
                    Text(
                        text = it,
                        style = LemmaTheme.typography.body,
                        color = LemmaTheme.colors.textTertiary,
                        maxLines = 1,
                        modifier = Modifier.padding(end = 4.dp),
                    )
                }
                Icon(
                    painter = painterResource(R.drawable.icon_chevron_right),
                    contentDescription = null,
                    tint = LemmaTheme.colors.textTertiary,
                    modifier = Modifier.size(20.dp),
                )
            }
        },
        colors = settingsRowColors(),
    ) {
        Text(
            text = title,
            style = LemmaTheme.typography.rowTitle,
            color = LemmaTheme.colors.text,
        )
    }
}
