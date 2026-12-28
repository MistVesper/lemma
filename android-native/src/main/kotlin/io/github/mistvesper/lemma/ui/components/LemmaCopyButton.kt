package io.github.mistvesper.lemma.ui.components

import android.widget.Toast
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

internal const val COPIED_MILLIS = 2_000L
private const val ENTER_SCALE = 0.8f

private enum class CopyFeedback {
    Idle,
    Copied,
    Failed,
}

/**
 * Copies [text] to the clipboard; for two seconds afterwards the button announces success with a
 * check icon or reports a clipboard failure in its label, danger tint, and a toast instead of
 * [label].
 */
@Composable
fun LemmaCopyButton(
    text: String,
    label: String,
    modifier: Modifier = Modifier,
    iconSize: Dp = 16.dp,
) {
    val clipboard = LocalClipboard.current
    val context = LocalContext.current
    val copyFailedLabel = stringResource(R.string.common_copy_failed)
    val scope = rememberCoroutineScope()
    var feedback by remember { mutableStateOf(CopyFeedback.Idle) }
    LaunchedEffect(feedback) {
        if (feedback != CopyFeedback.Idle) {
            delay(COPIED_MILLIS)
            feedback = CopyFeedback.Idle
        }
    }
    val motion = MaterialTheme.motionScheme
    val description =
        when (feedback) {
            CopyFeedback.Idle -> label
            CopyFeedback.Copied -> stringResource(R.string.common_copied)
            CopyFeedback.Failed -> copyFailedLabel
        }
    IconButton(
        onClick = {
            scope.launch {
                if (clipboard.copyPlainText(text)) {
                    feedback = CopyFeedback.Copied
                } else {
                    feedback = CopyFeedback.Failed
                    Toast.makeText(context, copyFailedLabel, Toast.LENGTH_SHORT).show()
                }
            }
        },
        modifier =
            modifier.size(48.dp).semantics {
                contentDescription = description
                liveRegion = LiveRegionMode.Polite
            },
    ) {
        AnimatedContent(
            targetState = feedback,
            transitionSpec = {
                fadeIn(motion.fastEffectsSpec()) +
                    scaleIn(motion.fastSpatialSpec(), initialScale = ENTER_SCALE) togetherWith
                    fadeOut(motion.fastEffectsSpec())
            },
        ) { state ->
            Icon(
                painter =
                    painterResource(
                        if (state == CopyFeedback.Copied) R.drawable.icon_check
                        else R.drawable.icon_copy
                    ),
                contentDescription = null,
                tint =
                    if (state == CopyFeedback.Failed) LemmaTheme.colors.danger
                    else LemmaTheme.colors.textSecondary,
                modifier = Modifier.size(iconSize),
            )
        }
    }
}
