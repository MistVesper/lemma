package io.github.mistvesper.lemma

import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.material3.MotionScheme
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavDestination.Companion.hasRoute

private const val SEEK_MILLIS = 260
private const val SLIDE_DIVISOR = 5

/**
 * How a page comes in: from the end edge when [forward], else from the start edge. A page that
 * takes over from the engine gate only fades in.
 */
internal fun AnimatedContentTransitionScope<NavBackStackEntry>.pageEnter(
    forward: Boolean,
    motion: MotionScheme,
): EnterTransition =
    if (crossesGate()) {
        fadeIn(motion.fastEffectsSpec())
    } else {
        slideInHorizontally(motion.defaultSpatialSpec()) { width ->
            if (forward) width / SLIDE_DIVISOR else -width / SLIDE_DIVISOR
        } + fadeIn(motion.defaultEffectsSpec())
    }

/** How a page leaves: the counterpart of [pageEnter] for the page below it. */
internal fun AnimatedContentTransitionScope<NavBackStackEntry>.pageExit(
    forward: Boolean,
    motion: MotionScheme,
): ExitTransition =
    if (crossesGate()) {
        fadeOut(motion.fastEffectsSpec())
    } else {
        slideOutHorizontally(motion.defaultSpatialSpec()) { width ->
            if (forward) -width / SLIDE_DIVISOR else width / SLIDE_DIVISOR
        } + fadeOut(motion.defaultEffectsSpec())
    }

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

/** Whether the change goes to or from a route that stands in for the app until the engine opens. */
private fun AnimatedContentTransitionScope<NavBackStackEntry>.crossesGate(): Boolean =
    listOf(initialState, targetState).any {
        it.destination.hasRoute<OpeningRoute>() || it.destination.hasRoute<EngineFailedRoute>()
    }
