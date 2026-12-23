package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.ClientFailure
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.failedPreconditionFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.invalidArgumentFailure
import io.github.mistvesper.lemma.client.notFoundFailure
import io.github.mistvesper.lemma.client.permissionDeniedFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
import io.github.mistvesper.lemma.client.resourceExhaustedFailure
import io.github.mistvesper.lemma.client.unauthenticatedFailure
import io.github.mistvesper.lemma.client.unavailableFailure
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.ui.agent.FailureAction.NewSession
import io.github.mistvesper.lemma.ui.agent.FailureAction.OpenProviderSettings
import io.github.mistvesper.lemma.ui.agent.FailureAction.Retry
import io.github.mistvesper.lemma.ui.agent.FailureAction.SwitchModel
import kotlin.test.Test
import kotlin.test.assertEquals

class FailureActionsTest {

    @Test
    fun everyKindAndReasonOffersTheActionsThatResolveIt() {
        val cases =
            listOf(
                unauthenticatedFailure(FailureReason.ApiKeyInvalid) to listOf(OpenProviderSettings),
                permissionDeniedFailure(FailureReason.ProviderDenied) to
                    listOf(OpenProviderSettings),
                failedPreconditionFailure(FailureReason.EndpointMismatch) to
                    listOf(OpenProviderSettings),
                failedPreconditionFailure(FailureReason.SessionBusy) to emptyList(),
                failedPreconditionFailure(FailureReason.ApiKeyRequired) to emptyList(),
                unavailableFailure(FailureReason.ProviderUnreachable) to
                    listOf(Retry, OpenProviderSettings),
                unavailableFailure(FailureReason.ProviderFailure) to listOf(Retry, SwitchModel),
                unavailableFailure(FailureReason.ProviderTimeout) to listOf(Retry),
                unavailableFailure(FailureReason.ReplyInterrupted) to listOf(Retry),
                engineDisconnectedFailure() to emptyList(),
                requestTimeoutFailure() to emptyList(),
                resourceExhaustedFailure(FailureReason.RateLimited) to listOf(Retry),
                resourceExhaustedFailure(FailureReason.RateOrQuota) to listOf(Retry),
                resourceExhaustedFailure(FailureReason.QuotaExhausted) to listOf(SwitchModel),
                notFoundFailure(FailureReason.ModelNotFound) to listOf(SwitchModel),
                notFoundFailure(FailureReason.SessionNotFound) to emptyList(),
                notFoundFailure(FailureReason.ProviderNotFound) to emptyList(),
                notFoundFailure(FailureReason.MessageNotFound) to emptyList(),
                notFoundFailure(FailureReason.DirectoryNotFound) to emptyList(),
                invalidArgumentFailure(FailureReason.ContextLimit) to
                    listOf(NewSession, SwitchModel),
                invalidArgumentFailure(FailureReason.ProviderRejected) to emptyList(),
                fieldFailure(listOf(violation(Field.SessionTitle, FieldRule.REQUIRED))) to
                    emptyList(),
                generalFailure() to emptyList(),
            )

        cases.forEach { (failure, actions) ->
            assertEquals(actions, failureActions(failure), failure.toString())
        }
    }

    @Test
    fun anUnknownReasonKeepsTheActionsItsKindAlwaysOffers() {
        val cases: List<Pair<ClientFailure, List<FailureAction>>> =
            listOf(
                invalidArgumentFailure(FailureReason.ProviderRejected) to emptyList(),
                invalidArgumentFailure(FailureReason.InvalidFields(emptyList())) to emptyList(),
                notFoundFailure(FailureReason.SessionNotFound) to emptyList(),
                notFoundFailure(FailureReason.ProviderNotFound) to emptyList(),
                notFoundFailure(FailureReason.MessageNotFound) to emptyList(),
                notFoundFailure(FailureReason.DirectoryNotFound) to emptyList(),
                failedPreconditionFailure(FailureReason.SessionBusy) to emptyList(),
                failedPreconditionFailure(FailureReason.ApiKeyRequired) to emptyList(),
                generalFailure() to emptyList(),
                engineDisconnectedFailure() to emptyList(),
                requestTimeoutFailure() to emptyList(),
            )

        cases.forEach { (failure, actions) ->
            assertEquals(actions, failureActions(failure), failure.toString())
        }
    }
}
