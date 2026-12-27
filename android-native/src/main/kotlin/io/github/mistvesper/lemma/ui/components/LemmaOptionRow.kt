package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.rowTitle

/** The radio button at [index] of the [count] rows in its group, with a check when [selected]. */
@Composable
fun LemmaOptionRow(
    title: String,
    selected: Boolean,
    index: Int,
    count: Int,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int? = null,
    enabled: Boolean = true,
) {
    val haptics = LocalHapticFeedback.current
    SegmentedListItem(
        selected = selected,
        onClick = {
            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
            onClick()
        },
        shapes = ListItemDefaults.segmentedShapes(index = index, count = count),
        modifier = modifier.fillMaxWidth(),
        enabled = enabled,
        leadingContent =
            icon?.let {
                {
                    Icon(
                        painter = painterResource(it),
                        contentDescription = null,
                        tint = LemmaTheme.colors.textSecondary,
                        modifier = Modifier.size(22.dp),
                    )
                }
            },
        trailingContent =
            if (selected) {
                {
                    Icon(
                        painter = painterResource(R.drawable.icon_check),
                        contentDescription = null,
                        tint = LemmaTheme.colors.primary,
                        modifier = Modifier.size(20.dp),
                    )
                }
            } else {
                null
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
