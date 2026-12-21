package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.DataLoss
import io.github.mistvesper.gen.lemma.v1.FailedPrecondition
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.Internal
import io.github.mistvesper.gen.lemma.v1.InvalidArgument
import io.github.mistvesper.gen.lemma.v1.NotFound
import io.github.mistvesper.gen.lemma.v1.PermissionDenied
import io.github.mistvesper.gen.lemma.v1.ResourceExhausted
import io.github.mistvesper.gen.lemma.v1.Unauthenticated
import io.github.mistvesper.gen.lemma.v1.Unavailable
import io.github.mistvesper.lemma.client.dataLossFailure
import io.github.mistvesper.lemma.client.failedPreconditionFailure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.invalidArgumentFailure
import io.github.mistvesper.lemma.client.notFoundFailure
import io.github.mistvesper.lemma.client.permissionDeniedFailure
import io.github.mistvesper.lemma.client.resourceExhaustedFailure
import io.github.mistvesper.lemma.client.unauthenticatedFailure
import io.github.mistvesper.lemma.client.unavailableFailure
import io.github.mistvesper.lemma.ui.agent.FailureAction.NewSession
import io.github.mistvesper.lemma.ui.agent.FailureAction.OpenProviderSettings
import io.github.mistvesper.lemma.ui.agent.FailureAction.Retry
import io.github.mistvesper.lemma.ui.agent.FailureAction.SwitchModel
import kotlin.test.Test
import kotlin.test.assertEquals

private const val UNKNOWN = 999

class FailureActionsTest {

    @Test
    fun everyKindAndReasonOffersTheActionsThatResolveIt() {
        val cases =
            listOf(
                unauthenticatedFailure(Unauthenticated.Reason.REASON_API_KEY_INVALID) to
                    listOf(OpenProviderSettings),
                unauthenticatedFailure(Unauthenticated.Reason.REASON_UNSPECIFIED) to
                    listOf(OpenProviderSettings),
                permissionDeniedFailure(PermissionDenied.Reason.REASON_PROVIDER_DENIED) to
                    listOf(OpenProviderSettings),
                permissionDeniedFailure(PermissionDenied.Reason.REASON_UNSPECIFIED) to
                    listOf(OpenProviderSettings),
                failedPreconditionFailure(FailedPrecondition.Reason.REASON_ENDPOINT_MISMATCH) to
                    listOf(OpenProviderSettings),
                failedPreconditionFailure(FailedPrecondition.Reason.REASON_SESSION_BUSY) to
                    emptyList(),
                failedPreconditionFailure(FailedPrecondition.Reason.REASON_API_KEY_REQUIRED) to
                    emptyList(),
                failedPreconditionFailure(FailedPrecondition.Reason.REASON_UNSPECIFIED) to
                    emptyList(),
                unavailableFailure(Unavailable.Reason.REASON_PROVIDER_UNREACHABLE) to
                    listOf(Retry, OpenProviderSettings),
                unavailableFailure(Unavailable.Reason.REASON_PROVIDER_FAILURE) to
                    listOf(Retry, SwitchModel),
                unavailableFailure(Unavailable.Reason.REASON_PROVIDER_TIMEOUT) to listOf(Retry),
                unavailableFailure(Unavailable.Reason.REASON_REPLY_INTERRUPTED) to listOf(Retry),
                unavailableFailure(Unavailable.Reason.REASON_ENGINE_DISCONNECTED) to emptyList(),
                unavailableFailure(Unavailable.Reason.REASON_REQUEST_TIMEOUT) to emptyList(),
                unavailableFailure(Unavailable.Reason.REASON_UNSPECIFIED) to emptyList(),
                resourceExhaustedFailure(ResourceExhausted.Reason.REASON_RATE_LIMITED) to
                    listOf(Retry),
                resourceExhaustedFailure(ResourceExhausted.Reason.REASON_RATE_OR_QUOTA) to
                    listOf(Retry),
                resourceExhaustedFailure(ResourceExhausted.Reason.REASON_QUOTA_EXHAUSTED) to
                    listOf(SwitchModel),
                resourceExhaustedFailure(ResourceExhausted.Reason.REASON_UNSPECIFIED) to
                    emptyList(),
                notFoundFailure(NotFound.Resource.RESOURCE_MODEL) to listOf(SwitchModel),
                notFoundFailure(NotFound.Resource.RESOURCE_SESSION) to emptyList(),
                notFoundFailure(NotFound.Resource.RESOURCE_PROVIDER) to emptyList(),
                notFoundFailure(NotFound.Resource.RESOURCE_MESSAGE) to emptyList(),
                notFoundFailure(NotFound.Resource.RESOURCE_DIRECTORY) to emptyList(),
                notFoundFailure(NotFound.Resource.RESOURCE_UNSPECIFIED) to emptyList(),
                invalidArgumentFailure(InvalidArgument.Reason.REASON_CONTEXT_LIMIT) to
                    listOf(NewSession, SwitchModel),
                invalidArgumentFailure(InvalidArgument.Reason.REASON_PROVIDER_REJECTED) to
                    emptyList(),
                invalidArgumentFailure(InvalidArgument.Reason.REASON_FIELD) to emptyList(),
                invalidArgumentFailure(InvalidArgument.Reason.REASON_UNSPECIFIED) to emptyList(),
                generalFailure() to emptyList(),
                Failure.getDefaultInstance() to emptyList(),
            )

        cases.forEach { (failure, actions) ->
            assertEquals(actions, failureActions(failure), failure.toString())
        }
    }

    @Test
    fun anUnknownReasonKeepsTheActionsItsKindAlwaysOffers() {
        val cases =
            listOf(
                Failure.newBuilder()
                    .setInvalidArgument(InvalidArgument.newBuilder().setReasonValue(UNKNOWN))
                    .build() to emptyList(),
                Failure.newBuilder()
                    .setNotFound(NotFound.newBuilder().setResourceValue(UNKNOWN))
                    .build() to emptyList(),
                Failure.newBuilder()
                    .setFailedPrecondition(FailedPrecondition.newBuilder().setReasonValue(UNKNOWN))
                    .build() to emptyList(),
                Failure.newBuilder()
                    .setUnauthenticated(Unauthenticated.newBuilder().setReasonValue(UNKNOWN))
                    .build() to listOf(OpenProviderSettings),
                Failure.newBuilder()
                    .setPermissionDenied(PermissionDenied.newBuilder().setReasonValue(UNKNOWN))
                    .build() to listOf(OpenProviderSettings),
                Failure.newBuilder()
                    .setResourceExhausted(ResourceExhausted.newBuilder().setReasonValue(UNKNOWN))
                    .build() to emptyList(),
                Failure.newBuilder()
                    .setUnavailable(Unavailable.newBuilder().setReasonValue(UNKNOWN))
                    .build() to emptyList(),
                Failure.newBuilder()
                    .setInternal(Internal.newBuilder().setReasonValue(UNKNOWN))
                    .build() to emptyList(),
                dataLossFailure(DataLoss.Reason.REASON_UNSPECIFIED) to emptyList(),
            )

        cases.forEach { (failure, actions) ->
            assertEquals(actions, failureActions(failure), failure.toString())
        }
    }
}
