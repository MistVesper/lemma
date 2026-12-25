package io.github.mistvesper.lemma.ui.session

import androidx.annotation.StringRes
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.surface.SessionMarker
import io.github.mistvesper.lemma.theme.LemmaColorScheme

@get:StringRes
internal val SessionMarker.description: Int
    get() =
        when (this) {
            SessionMarker.RUNNING -> R.string.session_marker_running
            SessionMarker.FINISHED -> R.string.session_marker_finished
            SessionMarker.FAILED -> R.string.session_marker_failed
        }

/** A dot while running, else a square. */
internal val SessionMarker.shape: Shape
    get() = if (this == SessionMarker.RUNNING) CircleShape else RectangleShape

/** Whether the shape is hollow, as it is after a failure. */
internal val SessionMarker.outlined: Boolean
    get() = this == SessionMarker.FAILED

internal fun SessionMarker.color(colors: LemmaColorScheme): Color =
    if (this == SessionMarker.RUNNING) colors.brand else colors.completion
