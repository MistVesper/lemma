package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.ClientFailure
import io.github.mistvesper.lemma.core.FailureReason

/**
 * The actions that resolve [failure], most recommended first; a failure the user cannot act on
 * besides reading its detail has none.
 */
internal fun failureActions(failure: ClientFailure): List<FailureAction> =
    when (failure) {
        is ClientFailure.Answered -> reasonActions(failure.failure.reason)
        ClientFailure.EngineDisconnected,
        ClientFailure.RequestTimeout -> emptyList()
    }

private fun reasonActions(reason: FailureReason): List<FailureAction> =
    when (reason) {
        FailureReason.ApiKeyInvalid,
        FailureReason.ProviderDenied,
        FailureReason.EndpointMismatch -> listOf(FailureAction.OpenProviderSettings)
        FailureReason.ContextLimit -> listOf(FailureAction.NewSession, FailureAction.SwitchModel)
        FailureReason.ModelNotFound,
        FailureReason.QuotaExhausted -> listOf(FailureAction.SwitchModel)
        FailureReason.RateLimited,
        FailureReason.RateOrQuota,
        FailureReason.ProviderTimeout,
        FailureReason.ReplyInterrupted -> listOf(FailureAction.Retry)
        FailureReason.ProviderUnreachable ->
            listOf(FailureAction.Retry, FailureAction.OpenProviderSettings)
        FailureReason.ProviderFailure -> listOf(FailureAction.Retry, FailureAction.SwitchModel)
        is FailureReason.InvalidFields,
        FailureReason.ProviderRejected,
        FailureReason.SessionNotFound,
        FailureReason.ProviderNotFound,
        FailureReason.MessageNotFound,
        FailureReason.DirectoryNotFound,
        FailureReason.SessionBusy,
        FailureReason.ApiKeyRequired,
        FailureReason.Internal -> emptyList()
    }
