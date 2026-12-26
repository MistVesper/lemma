package io.github.mistvesper.lemma

import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavDestination.Companion.hasRoute

private const val PAGE_MILLIS = 260
private const val GATE_MILLIS = 120
private const val SLIDE_DIVISOR = 5
private val ENTER_EASING = CubicBezierEasing(0.2f, 0f, 0f, 1f)
private val EXIT_EASING = CubicBezierEasing(0.4f, 0f, 1f, 1f)

/**
 * How a page comes in: from the end edge when [forward], else from the start edge. A page that
 * takes over from the engine gate only fades in.
 */
internal fun AnimatedContentTransitionScope<NavBackStackEntry>.pageEnter(
    forward: Boolean
): EnterTransition =
    if (crossesGate()) {
        fadeIn(tween(GATE_MILLIS))
    } else {
        slideInHorizontally(tween(PAGE_MILLIS, easing = ENTER_EASING)) { width ->
            if (forward) width / SLIDE_DIVISOR else -width / SLIDE_DIVISOR
        } + fadeIn(tween(PAGE_MILLIS, easing = ENTER_EASING))
    }

/** How a page leaves: the counterpart of [pageEnter] for the page below it. */
internal fun AnimatedContentTransitionScope<NavBackStackEntry>.pageExit(
    forward: Boolean
): ExitTransition =
    if (crossesGate()) {
        fadeOut(tween(GATE_MILLIS))
    } else {
        slideOutHorizontally(tween(PAGE_MILLIS, easing = EXIT_EASING)) { width ->
            if (forward) -width / SLIDE_DIVISOR else width / SLIDE_DIVISOR
        } + fadeOut(tween(PAGE_MILLIS, easing = EXIT_EASING))
    }

/** Whether the change goes to or from a route that stands in for the app until the engine opens. */
private fun AnimatedContentTransitionScope<NavBackStackEntry>.crossesGate(): Boolean =
    listOf(initialState, targetState).any {
        it.destination.hasRoute<OpeningRoute>() || it.destination.hasRoute<EngineFailedRoute>()
    }
