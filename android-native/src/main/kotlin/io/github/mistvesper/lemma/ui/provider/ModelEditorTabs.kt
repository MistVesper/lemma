package io.github.mistvesper.lemma.ui.provider

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme

/** A segmented control whose pill slides to the [selected] view of the model editor. */
@Composable
internal fun ModelEditorTabs(
    selected: ModelEditorTab,
    parameterCount: Int,
    onSelect: (ModelEditorTab) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LemmaTheme.colors
    BoxWithConstraints(
        modifier =
            modifier.fillMaxWidth().height(48.dp).clip(LemmaTheme.shapes.lg).background(colors.fill)
    ) {
        val segment = maxWidth / ModelEditorTab.entries.size
        val start by
            animateDpAsState(
                targetValue = segment * selected.ordinal,
                animationSpec = MaterialTheme.motionScheme.fastSpatialSpec(),
            )
        Box(
            modifier =
                Modifier.offset { IntOffset(start.roundToPx(), 0) }
                    .width(segment)
                    .fillMaxHeight()
                    .padding(3.dp)
                    .clip(LemmaTheme.shapes.md)
                    .background(if (colors.isDark) colors.selected else colors.surface)
                    .border(1.dp, colors.border, LemmaTheme.shapes.md)
        )
        Row(modifier = Modifier.fillMaxWidth().selectableGroup()) {
            ModelEditorTab.entries.forEach { tab ->
                Row(
                    modifier =
                        Modifier.weight(1f)
                            .fillMaxHeight()
                            .clip(LemmaTheme.shapes.md)
                            .selectable(
                                selected = tab == selected,
                                role = Role.Tab,
                                onClick = { onSelect(tab) },
                            ),
                    horizontalArrangement =
                        Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text =
                            stringResource(
                                when (tab) {
                                    ModelEditorTab.Model -> R.string.provider_model
                                    ModelEditorTab.Parameters -> R.string.provider_parameters
                                }
                            ),
                        style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
                        color = if (tab == selected) colors.text else colors.textSecondary,
                    )
                    if (tab == ModelEditorTab.Parameters) {
                        Text(
                            text = "$parameterCount",
                            style = LemmaTheme.typography.body.copy(fontFeatureSettings = "tnum"),
                            color = colors.textSecondary,
                        )
                    }
                }
            }
        }
    }
}
