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
internal fun failureActions(failure: Failure): List<FailureAction> {
    val kind: Failure.KindCase = failure.kindCase
    return when (kind) {
        Failure.KindCase.UNAUTHENTICATED,
        Failure.KindCase.PERMISSION_DENIED -> listOf(FailureAction.OpenProviderSettings)
        Failure.KindCase.FAILED_PRECONDITION ->
            when (failure.failedPrecondition.reason) {
                FailedPrecondition.Reason.REASON_ENDPOINT_MISMATCH ->
                    listOf(FailureAction.OpenProviderSettings)
                FailedPrecondition.Reason.REASON_SESSION_BUSY,
                FailedPrecondition.Reason.REASON_API_KEY_REQUIRED,
                FailedPrecondition.Reason.REASON_UNSPECIFIED,
                FailedPrecondition.Reason.UNRECOGNIZED -> emptyList()
            }
        Failure.KindCase.UNAVAILABLE ->
            when (failure.unavailable.reason) {
                Unavailable.Reason.REASON_PROVIDER_UNREACHABLE ->
                    listOf(FailureAction.Retry, FailureAction.OpenProviderSettings)
                Unavailable.Reason.REASON_PROVIDER_FAILURE ->
                    listOf(FailureAction.Retry, FailureAction.SwitchModel)
                Unavailable.Reason.REASON_PROVIDER_TIMEOUT,
                Unavailable.Reason.REASON_REPLY_INTERRUPTED -> listOf(FailureAction.Retry)
                Unavailable.Reason.REASON_ENGINE_DISCONNECTED,
                Unavailable.Reason.REASON_REQUEST_TIMEOUT,
                Unavailable.Reason.REASON_UNSPECIFIED,
                Unavailable.Reason.UNRECOGNIZED -> emptyList()
            }
        Failure.KindCase.RESOURCE_EXHAUSTED ->
            when (failure.resourceExhausted.reason) {
                ResourceExhausted.Reason.REASON_RATE_LIMITED,
                ResourceExhausted.Reason.REASON_RATE_OR_QUOTA -> listOf(FailureAction.Retry)
                ResourceExhausted.Reason.REASON_QUOTA_EXHAUSTED -> listOf(FailureAction.SwitchModel)
                ResourceExhausted.Reason.REASON_UNSPECIFIED,
                ResourceExhausted.Reason.UNRECOGNIZED -> emptyList()
            }
        Failure.KindCase.NOT_FOUND ->
            when (failure.notFound.resource) {
                NotFound.Resource.RESOURCE_MODEL -> listOf(FailureAction.SwitchModel)
                NotFound.Resource.RESOURCE_SESSION,
                NotFound.Resource.RESOURCE_PROVIDER,
                NotFound.Resource.RESOURCE_MESSAGE,
                NotFound.Resource.RESOURCE_DIRECTORY,
                NotFound.Resource.RESOURCE_UNSPECIFIED,
                NotFound.Resource.UNRECOGNIZED -> emptyList()
            }
        Failure.KindCase.INVALID_ARGUMENT ->
            when (failure.invalidArgument.reason) {
                InvalidArgument.Reason.REASON_CONTEXT_LIMIT ->
                    listOf(FailureAction.NewSession, FailureAction.SwitchModel)
                InvalidArgument.Reason.REASON_FIELD,
                InvalidArgument.Reason.REASON_PROVIDER_REJECTED,
                InvalidArgument.Reason.REASON_UNSPECIFIED,
                InvalidArgument.Reason.UNRECOGNIZED -> emptyList()
            }
        Failure.KindCase.DATA_LOSS,
        Failure.KindCase.INTERNAL,
        Failure.KindCase.KIND_NOT_SET -> emptyList()
    }
}
