package io.github.mistvesper.lemma.network

import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.Internal
import io.github.mistvesper.gen.lemma.v1.Unavailable

/**
 * The failure of a call that ended for a reason the engine did not name, with [detail] as cause.
 */
internal fun internalFailure(detail: String): Failure =
    Failure.newBuilder()
        .setInternal(Internal.newBuilder().setReason(Internal.Reason.REASON_GENERAL))
        .setDetail(detail)
        .build()

/** The failure of a request the engine never answered, for the client-only [reason]. */
internal fun unavailableFailure(reason: Unavailable.Reason, detail: String): Failure =
    Failure.newBuilder()
        .setUnavailable(Unavailable.newBuilder().setReason(reason))
        .setDetail(detail)
        .build()
