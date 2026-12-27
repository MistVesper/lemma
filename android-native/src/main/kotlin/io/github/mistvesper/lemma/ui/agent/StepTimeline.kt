package io.github.mistvesper.lemma.ui.agent

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.surface.StepSummary
import io.github.mistvesper.lemma.surface.StepView
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaDisclosureChevron
import io.github.mistvesper.lemma.ui.components.lemmaDisclosure

/**
 * A reply's thinking and tool calls in the order they happened, collapsed under a [summary] of what
 * it did, how many steps it took, and whether one failed without a later fix. Each row names its
 * step's verb, argument, backend, and failure; tapping a row calls [onOpenStep]. [key] keeps the
 * open state across recompositions.
 */
@Composable
internal fun StepTimeline(
    steps: List<StepView>,
    summary: StepSummary,
    key: String,
    onOpenStep: (stepId: String) -> Unit,
) {
    val motion = MaterialTheme.motionScheme
    var open by rememberSaveable(key) { mutableStateOf(false) }
    val stepCount = pluralStringResource(R.plurals.agent_step_count, steps.size, steps.size)
    val title =
        summaryParts(summary)
            .map { it.text() }
            .filter { it.isNotEmpty() }
            .joinToString(" · ")
            .ifEmpty { stepCount }
    Column {
        Row(
            modifier =
                Modifier.fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .clip(LemmaTheme.shapes.md)
                    .lemmaDisclosure(open) { open = !open }
                    .semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }
                    .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = title,
                style = LemmaTheme.typography.small.copy(fontWeight = FontWeight.Medium),
                color = LemmaTheme.colors.textSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            Text(
                text = stepCount,
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.textTertiary,
                maxLines = 1,
            )
            if (!open && steps.any { it.isError && !it.selfHealed }) {
                Text(
                    text = stringResource(R.string.agent_tool_call_failed),
                    style = LemmaTheme.typography.caption,
                    color = LemmaTheme.colors.warning,
                    maxLines = 1,
                )
            }
            LemmaDisclosureChevron(open)
        }
        AnimatedVisibility(
            visible = open,
            enter =
                fadeIn(motion.fastEffectsSpec()) + expandVertically(motion.defaultEffectsSpec()),
            exit =
                fadeOut(motion.fastEffectsSpec()) + shrinkVertically(motion.defaultEffectsSpec()),
        ) {
            Column(modifier = Modifier.padding(top = 2.dp)) {
                for (step in steps) StepRow(step) { onOpenStep(step.id) }
            }
        }
    }
}

@Composable
private fun StepRow(step: StepView, onClick: () -> Unit) {
    Row(
        modifier =
            Modifier.fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(LemmaTheme.shapes.md)
                .clickable(role = Role.Button, onClick = onClick)
                .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            text = stepVerb(step.label).text(),
            style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
            color =
                if (step.isError) LemmaTheme.colors.warning else LemmaTheme.colors.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.width(64.dp),
        )
        Text(
            text = stepArgument(step).text(),
            style = stepArgumentStyle(step),
            color = LemmaTheme.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        step.via?.let {
            Text(
                text = it,
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.textTertiary,
                maxLines = 1,
            )
        }
        stepFailure(step)?.let {
            Text(
                text = it.text(),
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.textTertiary,
                maxLines = 1,
            )
        }
    }
}

/** The style of [step]'s argument: small text for prose, monospaced captions for code. */
@Composable
@ReadOnlyComposable
internal fun stepArgumentStyle(step: StepView) =
    if (step.plainArgument) LemmaTheme.typography.small
    else LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily)
