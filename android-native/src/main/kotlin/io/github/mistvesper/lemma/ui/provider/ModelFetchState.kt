package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.i18n.FailureNotice

/** The request for the models upstream lists, from its start until the user picked some. */
internal sealed interface ModelFetchState {
    data object Idle : ModelFetchState

    data object Fetching : ModelFetchState

    /** The user picks from the fetched model IDs [remote]. */
    data class Picking(val remote: List<String>) : ModelFetchState

    data class Failed(val notice: FailureNotice) : ModelFetchState
}
