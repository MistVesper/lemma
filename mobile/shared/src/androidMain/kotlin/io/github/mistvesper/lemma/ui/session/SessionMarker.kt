package io.github.mistvesper.lemma.ui.session

import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import io.github.mistvesper.lemma.surface.SessionMarker
import io.github.mistvesper.lemma.theme.LemmaColorScheme
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.session_marker_failed
import lemma.mobile.shared.generated.resources.session_marker_finished
import lemma.mobile.shared.generated.resources.session_marker_running
import org.jetbrains.compose.resources.StringResource

internal val SessionMarker.description: StringResource
    get() =
        when (this) {
            SessionMarker.RUNNING -> Res.string.session_marker_running
            SessionMarker.FINISHED -> Res.string.session_marker_finished
            SessionMarker.FAILED -> Res.string.session_marker_failed
        }

/** A dot while running, else a square. */
internal val SessionMarker.shape: Shape
    get() = if (this == SessionMarker.RUNNING) CircleShape else RectangleShape

/** Whether the shape is hollow, as it is after a failure. */
internal val SessionMarker.outlined: Boolean
    get() = this == SessionMarker.FAILED

internal fun SessionMarker.color(colors: LemmaColorScheme): Color =
    if (this == SessionMarker.RUNNING) colors.brand else colors.completion
