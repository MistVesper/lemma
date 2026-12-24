package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.surface.ClientFailure

/** What an [OpenSession] asks of the screen around its turns. */
internal interface SessionHost {

    /** Replaces the composer text of [sessionId] with [text]. */
    fun replaceDraft(sessionId: String, text: String)

    /** Returns unsent [text] to the composer of [sessionId] unless other text was typed since. */
    fun restoreDraft(sessionId: String, text: String)

    /** Tells the user why an action failed. */
    fun notify(failure: ClientFailure)
}
