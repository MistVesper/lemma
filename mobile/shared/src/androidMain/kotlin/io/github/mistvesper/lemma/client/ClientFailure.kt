package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.core.Failure

/** Why a call failed: the failure the engine answered with, or a reason only the client knows. */
sealed interface ClientFailure {

    /** The raw diagnostic a copy action offers; empty when the reason says everything. */
    val detail: String

    /** The failure the engine answered with. */
    data class Answered(val failure: Failure) : ClientFailure {
        override val detail: String = failure.detail
    }

    /** The engine is closed, so the call never reached it. */
    data object EngineDisconnected : ClientFailure {
        override val detail: String = ""
    }

    /** The call exceeded the client's deadline. */
    data object RequestTimeout : ClientFailure {
        override val detail: String = ""
    }
}
