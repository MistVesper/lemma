package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.core.Failure
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.FieldViolation
import io.github.mistvesper.lemma.surface.ClientFailure

/** The violation of [field] for breaking [rule]. */
fun violation(field: Field, rule: FieldRule): FieldViolation = FieldViolation(field, rule)

/** The failure a settled message or a turn carries for [reason], with [detail] as its cause. */
fun failure(reason: FailureReason, detail: String = ""): Failure = Failure(reason, detail)

/** The failure of a call the engine answered with [reason], with [detail] as its cause. */
fun answeredFailure(reason: FailureReason, detail: String = ""): ClientFailure =
    ClientFailure.Answered(failure(reason, detail))

/** The failure of a request that broke a rule, listing every entry of [violations]. */
fun fieldFailure(violations: List<FieldViolation>, detail: String = ""): ClientFailure =
    answeredFailure(FailureReason.InvalidFields(violations), detail)

/** The failure of a request the engine or a provider refused for [reason]. */
fun invalidArgumentFailure(reason: FailureReason, detail: String = ""): ClientFailure =
    answeredFailure(reason, detail)

/** The failure of a call for a [resource] the engine does not have. */
fun notFoundFailure(resource: FailureReason, detail: String = ""): ClientFailure =
    answeredFailure(resource, detail)

/** The failure of a call the engine refused for [reason]. */
fun failedPreconditionFailure(reason: FailureReason, detail: String = ""): ClientFailure =
    answeredFailure(reason, detail)

/** The failure of a call whose API key the provider rejected for [reason]. */
fun unauthenticatedFailure(reason: FailureReason, detail: String = ""): ClientFailure =
    answeredFailure(reason, detail)

/** The failure of a call the provider denied for [reason]. */
fun permissionDeniedFailure(reason: FailureReason, detail: String = ""): ClientFailure =
    answeredFailure(reason, detail)

/** The failure of a call that ran out of a provider resource for [reason]. */
fun resourceExhaustedFailure(reason: FailureReason, detail: String = ""): ClientFailure =
    answeredFailure(reason, detail)

/** The failure of a call that ended for [reason], with [detail] as its cause. */
fun unavailableFailure(reason: FailureReason, detail: String = ""): ClientFailure =
    answeredFailure(reason, detail)

/** The failure of a call that lost stored data for [reason]. */
fun dataLossFailure(reason: FailureReason, detail: String = ""): ClientFailure =
    answeredFailure(reason, detail)

/** The failure of a call that ended for a reason the engine did not name. */
fun generalFailure(detail: String = ""): ClientFailure =
    answeredFailure(FailureReason.Internal, detail)

/**
 * The failure of a request that never reached the engine; the client infers it without a detail.
 */
fun engineDisconnectedFailure(): ClientFailure = ClientFailure.EngineDisconnected

/** The failure of a request that exceeded the client deadline; it carries no detail. */
fun requestTimeoutFailure(): ClientFailure = ClientFailure.RequestTimeout
