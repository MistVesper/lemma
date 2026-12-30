package io.github.mistvesper.lemma

import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.material3.MotionScheme

private const val SEEK_MILLIS = 260
private const val SLIDE_DIVISOR = 5

/** How a page comes in: from the end edge when [forward], else from the start edge. */
internal fun pageEnter(forward: Boolean, motion: MotionScheme): EnterTransition =
    slideInHorizontally(motion.defaultSpatialSpec()) { width ->
        if (forward) width / SLIDE_DIVISOR else -width / SLIDE_DIVISOR
    } + fadeIn(motion.defaultEffectsSpec())

/** How a page leaves: the counterpart of [pageEnter] for the page below it. */
internal fun pageExit(forward: Boolean, motion: MotionScheme): ExitTransition =
    slideOutHorizontally(motion.defaultSpatialSpec()) { width ->
        if (forward) -width / SLIDE_DIVISOR else width / SLIDE_DIVISOR
    } + fadeOut(motion.defaultEffectsSpec())

/** How the page below comes in during a back gesture, in proportion to the gesture's progress. */
internal fun seekablePopEnter(): EnterTransition =
    slideInHorizontally(tween(SEEK_MILLIS, easing = LinearEasing)) { width ->
        -width / SLIDE_DIVISOR
    } + fadeIn(tween(SEEK_MILLIS, easing = LinearEasing))

/** How the open page leaves during a back gesture: the counterpart of [seekablePopEnter]. */
internal fun seekablePopExit(): ExitTransition =
    slideOutHorizontally(tween(SEEK_MILLIS, easing = LinearEasing)) { width ->
        width / SLIDE_DIVISOR
    } + fadeOut(tween(SEEK_MILLIS, easing = LinearEasing))
