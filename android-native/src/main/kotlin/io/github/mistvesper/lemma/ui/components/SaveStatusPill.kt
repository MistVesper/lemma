package io.github.mistvesper.lemma.ui.components

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.i18n.failureNotice
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.theme.LemmaTheme

private const val HIDDEN_SCALE = 0.97f

/** The hidden pill stands this fraction of its height higher. */
private const val HIDDEN_RISE_DIVISOR = 4

/**
 * The floating [status] of the automatic saves of a page. A failure opens a sheet with its reasons,
 * where [onRevert] restores the stored values and [onRetry] runs the saves again unless every
 * failure names refused fields. Fields the engine refused announce themselves.
 */
@Composable
internal fun SaveStatusPill(
    status: SaveStatus,
    onRetry: () -> Unit,
    onRevert: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var open by rememberSaveable { mutableStateOf(false) }
    var shown by remember { mutableStateOf(status) }
    if (status != SaveStatus.Idle) shown = status
    val motion = MaterialTheme.motionScheme

    AnimatedVisibility(
        visible = status != SaveStatus.Idle,
        modifier = modifier,
        enter =
            fadeIn(motion.fastEffectsSpec()) +
                scaleIn(motion.fastSpatialSpec(), initialScale = HIDDEN_SCALE) +
                slideInVertically(motion.fastSpatialSpec()) { -it / HIDDEN_RISE_DIVISOR },
        exit =
            fadeOut(motion.fastEffectsSpec()) +
                scaleOut(motion.fastSpatialSpec(), targetScale = HIDDEN_SCALE) +
                slideOutVertically(motion.fastSpatialSpec()) { -it / HIDDEN_RISE_DIVISOR },
    ) {
        Box(
            modifier =
                Modifier.minimumInteractiveComponentSize()
                    .shadow(4.dp, CircleShape)
                    .clip(CircleShape)
                    .background(LemmaTheme.colors.surfaceHigh)
                    .border(1.dp, LemmaTheme.colors.outline, CircleShape)
        ) {
            AnimatedContent(
                targetState = shown,
                contentKey = { it::class },
                transitionSpec = {
                    fadeIn(motion.fastEffectsSpec()) togetherWith
                        fadeOut(motion.fastEffectsSpec()) using
                        SizeTransform { _, _ -> motion.defaultEffectsSpec() }
                },
                contentAlignment = Alignment.Center,
            ) { state ->
                StatusLabel(state, onOpen = { open = true })
            }
        }
    }

    if (open && status is SaveStatus.Failed) {
        SaveFailureSheet(
            failures = status.causes.values.toSet(),
            onRetry = {
                open = false
                onRetry()
            },
            onRevert = {
                open = false
                onRevert()
            },
            onDismiss = { open = false },
        )
    }
}

@Composable
private fun StatusLabel(status: SaveStatus, onOpen: () -> Unit) {
    when (status) {
        SaveStatus.Idle,
        SaveStatus.Saving ->
            PillLabel(
                text = stringResource(R.string.common_saving),
                color = LemmaTheme.colors.textSecondary,
            ) {
                LemmaSpinner(color = LemmaTheme.colors.textSecondary)
            }
        SaveStatus.Saved ->
            PillLabel(
                text = stringResource(R.string.common_saved),
                color = LemmaTheme.colors.success,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                weight = FontWeight.Medium,
            ) {
                PillIcon(R.drawable.icon_check, LemmaTheme.colors.success)
            }
        is SaveStatus.Failed ->
            PillLabel(
                text = stringResource(R.string.common_save_failed),
                color = LemmaTheme.colors.danger,
                modifier =
                    Modifier.clickable(role = Role.Button, onClick = onOpen).semantics {
                        if (status.causes.values.any { !it.refusesFields }) {
                            liveRegion = LiveRegionMode.Polite
                        }
                    },
                weight = FontWeight.Medium,
            ) {
                PillIcon(R.drawable.icon_x, LemmaTheme.colors.danger)
            }
    }
}

@Composable
private fun PillLabel(
    text: String,
    color: Color,
    modifier: Modifier = Modifier,
    weight: FontWeight = FontWeight.Normal,
    icon: @Composable () -> Unit,
) {
    Row(
        modifier = modifier.heightIn(min = 32.dp).padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        icon()
        Text(
            text = text,
            style = LemmaTheme.typography.small.copy(fontWeight = weight),
            color = color,
            maxLines = 1,
        )
    }
}

@Composable
private fun PillIcon(icon: Int, tint: Color) {
    Icon(
        painter = painterResource(icon),
        contentDescription = null,
        tint = tint,
        modifier = Modifier.size(14.dp),
    )
}

@Composable
private fun SaveFailureSheet(
    failures: Set<ClientFailure>,
    onRetry: () -> Unit,
    onRevert: () -> Unit,
    onDismiss: () -> Unit,
) {
    LemmaBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.common_save_failed)) {
        failures.forEach { FailureNoticeText(failureNotice(it)) }
        Row(
            modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
        ) {
            LemmaButton(
                text = stringResource(R.string.common_revert_changes),
                onClick = onRevert,
                variant = LemmaButtonVariant.Secondary,
            )
            if (failures.any { !it.refusesFields }) {
                LemmaButton(text = stringResource(R.string.common_retry), onClick = onRetry)
            }
        }
    }
}
