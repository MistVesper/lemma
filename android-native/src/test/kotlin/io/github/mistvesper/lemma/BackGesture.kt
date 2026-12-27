package io.github.mistvesper.lemma

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.navigationevent.DirectNavigationEventInput
import androidx.navigationevent.NavigationEvent
import androidx.navigationevent.compose.LocalNavigationEventDispatcherOwner

/** A back gesture from the start edge, driven step by step on the content that has [Source]. */
class BackGesture(private val compose: ComposeTestRule) {
    private val input = DirectNavigationEventInput()

    /** Connects the gesture to the back handlers of the composition it is called in. */
    @Composable
    fun Source() {
        val dispatcher =
            checkNotNull(LocalNavigationEventDispatcherOwner.current).navigationEventDispatcher
        DisposableEffect(dispatcher) {
            dispatcher.addInput(input)
            onDispose { dispatcher.removeInput(input) }
        }
    }

    /** Starts the gesture and moves it on to [progress]. */
    fun swipeTo(progress: Float) {
        compose.runOnIdle { input.backStarted(eventAt(0f)) }
        compose.runOnIdle { input.backProgressed(eventAt(progress)) }
        compose.waitForIdle()
    }

    fun complete() {
        compose.runOnIdle { input.backCompleted() }
        compose.waitForIdle()
    }

    fun cancel() {
        compose.runOnIdle { input.backCancelled() }
        compose.waitForIdle()
    }

    private fun eventAt(progress: Float) =
        NavigationEvent(swipeEdge = NavigationEvent.EDGE_LEFT, progress = progress)
}
