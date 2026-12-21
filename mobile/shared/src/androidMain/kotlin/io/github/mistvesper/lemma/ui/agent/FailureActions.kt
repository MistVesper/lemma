package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.FailedPrecondition
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.InvalidArgument
import io.github.mistvesper.gen.lemma.v1.NotFound
import io.github.mistvesper.gen.lemma.v1.ResourceExhausted
import io.github.mistvesper.gen.lemma.v1.Unavailable

/**
 * The actions that resolve [failure], most recommended first; a failure the user cannot act on
 * besides reading its detail has none.
 */
internal fun failureActions(failure: Failure): List<FailureAction> =
    when (failure.kindCase) {
        Failure.KindCase.UNAUTHENTICATED,
        Failure.KindCase.PERMISSION_DENIED -> listOf(FailureAction.OpenProviderSettings)
        Failure.KindCase.INVALID_ARGUMENT -> invalidArgumentActions(failure.invalidArgument.reason)
        Failure.KindCase.NOT_FOUND -> notFoundActions(failure.notFound.resource)
        Failure.KindCase.FAILED_PRECONDITION ->
            failedPreconditionActions(failure.failedPrecondition.reason)
        Failure.KindCase.RESOURCE_EXHAUSTED ->
            resourceExhaustedActions(failure.resourceExhausted.reason)
        Failure.KindCase.UNAVAILABLE -> unavailableActions(failure.unavailable.reason)
        else -> emptyList()
    }

private fun invalidArgumentActions(reason: InvalidArgument.Reason): List<FailureAction> =
    if (reason == InvalidArgument.Reason.REASON_CONTEXT_LIMIT) {
        listOf(FailureAction.NewSession, FailureAction.SwitchModel)
    } else {
        emptyList()
    }

private fun notFoundActions(resource: NotFound.Resource): List<FailureAction> =
    if (resource == NotFound.Resource.RESOURCE_MODEL) {
        listOf(FailureAction.SwitchModel)
    } else {
        emptyList()
    }

private fun failedPreconditionActions(reason: FailedPrecondition.Reason): List<FailureAction> =
    if (reason == FailedPrecondition.Reason.REASON_ENDPOINT_MISMATCH) {
        listOf(FailureAction.OpenProviderSettings)
    } else {
        emptyList()
    }

private fun resourceExhaustedActions(reason: ResourceExhausted.Reason): List<FailureAction> =
    when (reason) {
        ResourceExhausted.Reason.REASON_RATE_LIMITED,
        ResourceExhausted.Reason.REASON_RATE_OR_QUOTA -> listOf(FailureAction.Retry)
        ResourceExhausted.Reason.REASON_QUOTA_EXHAUSTED -> listOf(FailureAction.SwitchModel)
        else -> emptyList()
    }

private fun unavailableActions(reason: Unavailable.Reason): List<FailureAction> =
    when (reason) {
        Unavailable.Reason.REASON_PROVIDER_UNREACHABLE ->
            listOf(FailureAction.Retry, FailureAction.OpenProviderSettings)
        Unavailable.Reason.REASON_PROVIDER_FAILURE ->
            listOf(FailureAction.Retry, FailureAction.SwitchModel)
        Unavailable.Reason.REASON_PROVIDER_TIMEOUT,
        Unavailable.Reason.REASON_REPLY_INTERRUPTED -> listOf(FailureAction.Retry)
        else -> emptyList()
    }
