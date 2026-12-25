package io.github.mistvesper.lemma.i18n

import io.github.mistvesper.lemma.R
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
import kotlin.test.Test
import kotlin.test.assertEquals

class FailureTextTest {

    @Test
    fun everyReasonResolvesToItsOwnText() {
        val expected =
            listOf(
                R.string.failure_reason_context_limit to
                    invalidArgumentFailure(FailureReason.ContextLimit),
                R.string.failure_reason_provider_rejected to
                    invalidArgumentFailure(FailureReason.ProviderRejected),
                R.string.failure_reason_session_not_found to
                    notFoundFailure(FailureReason.SessionNotFound),
                R.string.failure_reason_provider_not_found to
                    notFoundFailure(FailureReason.ProviderNotFound),
                R.string.failure_reason_message_not_found to
                    notFoundFailure(FailureReason.MessageNotFound),
                R.string.failure_reason_directory_not_found to
                    notFoundFailure(FailureReason.DirectoryNotFound),
                R.string.failure_reason_data_dir_forbidden to
                    invalidArgumentFailure(FailureReason.DataDirForbidden),
                R.string.failure_reason_workspace_not_found to
                    notFoundFailure(FailureReason.WorkspaceNotFound),
                R.string.failure_reason_workspace_in_use to
                    failedPreconditionFailure(FailureReason.WorkspaceInUse),
                R.string.failure_reason_model_not_found to
                    notFoundFailure(FailureReason.ModelNotFound),
                R.string.failure_reason_session_busy to
                    failedPreconditionFailure(FailureReason.SessionBusy),
                R.string.failure_reason_api_key_required to
                    failedPreconditionFailure(FailureReason.ApiKeyRequired),
                R.string.failure_reason_endpoint_mismatch to
                    failedPreconditionFailure(FailureReason.EndpointMismatch),
                R.string.failure_reason_api_key_invalid to
                    unauthenticatedFailure(FailureReason.ApiKeyInvalid),
                R.string.failure_reason_provider_denied to
                    permissionDeniedFailure(FailureReason.ProviderDenied),
                R.string.failure_reason_rate_limited to
                    resourceExhaustedFailure(FailureReason.RateLimited),
                R.string.failure_reason_quota_exhausted to
                    resourceExhaustedFailure(FailureReason.QuotaExhausted),
                R.string.failure_reason_rate_or_quota to
                    resourceExhaustedFailure(FailureReason.RateOrQuota),
                R.string.failure_client_engine_disconnected to engineDisconnectedFailure(),
                R.string.failure_client_request_timeout to requestTimeoutFailure(),
                R.string.failure_reason_provider_unreachable to
                    unavailableFailure(FailureReason.ProviderUnreachable),
                R.string.failure_reason_provider_failure to
                    unavailableFailure(FailureReason.ProviderFailure),
                R.string.failure_reason_provider_timeout to
                    unavailableFailure(FailureReason.ProviderTimeout),
                R.string.failure_reason_reply_interrupted to
                    unavailableFailure(FailureReason.ReplyInterrupted),
                R.string.failure_reason_internal to generalFailure(),
                R.string.failure_reason_internal to fieldFailure(emptyList()),
            )

        assertEquals(
            expected.map { (id, _) -> UiText.Resource(id) },
            expected.map { (_, failure) -> failureText(failure) },
        )
    }

    @Test
    fun everyViolationResolvesToItsRuleWithTheFieldTextAsArgument() {
        assertEquals(
            VIOLATION_CASES.map { (rule, field, _) ->
                UiText.Lines(listOf(UiText.Resource(rule, listOf(UiText.Resource(field)))))
            },
            VIOLATION_CASES.map { (_, _, violation) ->
                failureText(fieldFailure(listOf(violation)))
            },
        )
    }

    @Test
    fun anUnsetKindOrUnknownValueFallsBackToTheGeneralText() {
        val noViolations = fieldFailure(emptyList())
        val general = UiText.Resource(R.string.failure_reason_internal)

        assertEquals(general, failureText(noViolations))
        assertEquals(general, otherNotice(noViolations, emptySet())?.text)
        assertEquals(null, fieldText(noViolations, Field.Model))
    }

    @Test
    fun aFailureWithoutInlineFieldsKeepsEveryViolationAsItsOwnLine() {
        val violations =
            listOf(
                violation(Field.ModelId(0), FieldRule.REQUIRED),
                violation(Field.ModelId(0), FieldRule.TAKEN),
            )
        val failure = fieldFailure(violations, detail = "two rows")

        assertEquals(
            UiText.Lines(
                listOf(
                    UiText.Resource(
                        R.string.failure_rule_required,
                        listOf(UiText.Resource(R.string.failure_field_model_id)),
                    ),
                    UiText.Resource(
                        R.string.failure_rule_taken,
                        listOf(UiText.Resource(R.string.failure_field_model_id)),
                    ),
                )
            ),
            failureText(failure),
        )
        assertEquals(FailureNotice(failureText(failure), "two rows"), failureNotice(failure))
    }

    @Test
    fun aFieldTextNamesOnlyItsOwnFieldAndLeavesTheRestToTheForm() {
        val failure =
            fieldFailure(
                listOf(
                    violation(Field.ProviderBaseUrl, FieldRule.MALFORMED),
                    violation(Field.ModelId(0), FieldRule.TAKEN),
                )
            )
        val inline = setOf(Field.ProviderBaseUrl)

        assertEquals(
            UiText.Lines(
                listOf(
                    UiText.Resource(
                        R.string.failure_rule_malformed,
                        listOf(UiText.Resource(R.string.failure_field_provider_base_url)),
                    )
                )
            ),
            fieldText(failure, Field.ProviderBaseUrl),
        )
        assertEquals(
            UiText.Lines(
                listOf(
                    UiText.Resource(
                        R.string.failure_rule_taken,
                        listOf(UiText.Resource(R.string.failure_field_model_id)),
                    )
                )
            ),
            otherNotice(failure, inline)?.text,
        )
        assertEquals(null, fieldText(failure, Field.SessionTitle))
        assertEquals(null, otherNotice(failure, inline + Field.ModelId(0)))
        assertEquals(
            UiText.Resource(R.string.failure_reason_internal),
            otherNotice(generalFailure(), inline)?.text,
        )
    }

    @Test
    fun aFieldTextTellsTheRowsOfAListApart() {
        val failure =
            fieldFailure(
                listOf(
                    violation(Field.EnvironmentPath(1), FieldRule.REQUIRED),
                    violation(Field.EnvironmentVariableKey(0), FieldRule.MALFORMED),
                )
            )
        val pathRequired =
            UiText.Lines(
                listOf(
                    UiText.Resource(
                        R.string.failure_rule_required,
                        listOf(UiText.Resource(R.string.failure_field_environment_path)),
                    )
                )
            )

        assertEquals(null, fieldText(failure, Field.EnvironmentPath(0)))
        assertEquals(pathRequired, fieldText(failure, Field.EnvironmentPath(1)))
        assertEquals(null, fieldText(failure, Field.EnvironmentVariableValue(0)))
        assertEquals(
            pathRequired,
            otherNotice(
                    failure,
                    setOf(Field.EnvironmentPath(0), Field.EnvironmentVariableKey(0)),
                )
                ?.text,
        )
    }
}
