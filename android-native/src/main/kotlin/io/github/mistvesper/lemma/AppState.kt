package io.github.mistvesper.lemma

import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.i18n.FailureNotice

/** The part of the app the engine state allows. */
sealed interface AppState {
    data object Opening : AppState

    data class Failed(val notice: FailureNotice) : AppState

    data class Ready(val api: LemmaApi) : AppState
}
