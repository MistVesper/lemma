package io.github.mistvesper.lemma.client

import io.github.mistvesper.gen.lemma.v1.DataLoss
import io.github.mistvesper.gen.lemma.v1.FailedPrecondition
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.FieldViolation
import io.github.mistvesper.gen.lemma.v1.Internal
import io.github.mistvesper.gen.lemma.v1.InvalidArgument
import io.github.mistvesper.gen.lemma.v1.NotFound
import io.github.mistvesper.gen.lemma.v1.Unavailable

/** The violation of [field] for breaking [rule]. */
fun violation(field: FieldViolation.Field, rule: FieldViolation.Rule): FieldViolation =
    FieldViolation.newBuilder().setField(field).setRule(rule).build()

/** The failure of a request that broke a rule, listing every entry of [violations]. */
fun fieldFailure(violations: List<FieldViolation>, detail: String = ""): Failure =
    Failure.newBuilder()
        .setInvalidArgument(
            InvalidArgument.newBuilder()
                .setReason(InvalidArgument.Reason.REASON_FIELD)
                .addAllFields(violations)
        )
        .setDetail(detail)
        .build()

/** The failure of a call for a [resource] the engine does not have. */
fun notFoundFailure(resource: NotFound.Resource, detail: String = ""): Failure =
    Failure.newBuilder()
        .setNotFound(NotFound.newBuilder().setResource(resource))
        .setDetail(detail)
        .build()

/** The failure of a call the engine refused for [reason]. */
fun failedPreconditionFailure(reason: FailedPrecondition.Reason, detail: String = ""): Failure =
    Failure.newBuilder()
        .setFailedPrecondition(FailedPrecondition.newBuilder().setReason(reason))
        .setDetail(detail)
        .build()

/** The failure of a call that lost stored data for [reason]. */
fun dataLossFailure(reason: DataLoss.Reason, detail: String = ""): Failure =
    Failure.newBuilder()
        .setDataLoss(DataLoss.newBuilder().setReason(reason))
        .setDetail(detail)
        .build()

/** The failure of a request that never reached the engine. */
fun engineDisconnectedFailure(detail: String = "offline"): Failure =
    Failure.newBuilder()
        .setUnavailable(
            Unavailable.newBuilder().setReason(Unavailable.Reason.REASON_ENGINE_DISCONNECTED)
        )
        .setDetail(detail)
        .build()

/** The failure of a request that exceeded the client deadline. */
fun requestTimeoutFailure(detail: String = "timed out"): Failure =
    Failure.newBuilder()
        .setUnavailable(
            Unavailable.newBuilder().setReason(Unavailable.Reason.REASON_REQUEST_TIMEOUT)
        )
        .setDetail(detail)
        .build()

/** The failure of a call that ended for a reason the engine did not name. */
fun generalFailure(detail: String = ""): Failure =
    Failure.newBuilder()
        .setInternal(Internal.newBuilder().setReason(Internal.Reason.REASON_GENERAL))
        .setDetail(detail)
        .build()
