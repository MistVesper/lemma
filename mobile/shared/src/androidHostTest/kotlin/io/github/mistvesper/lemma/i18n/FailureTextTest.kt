package io.github.mistvesper.lemma.i18n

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
import kotlin.test.assertTrue
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.allStringResources
import org.jetbrains.compose.resources.StringResource

private const val GENERAL = "failure_reason_internal"

class FailureTextTest {

    @Test
    fun everyReasonResolvesToTheResourceOfItsName() {
        val expected =
            listOf(
                "failure_reason_context_limit" to
                    invalidArgumentFailure(FailureReason.ContextLimit),
                "failure_reason_provider_rejected" to
                    invalidArgumentFailure(FailureReason.ProviderRejected),
                "failure_reason_session_not_found" to
                    notFoundFailure(FailureReason.SessionNotFound),
                "failure_reason_provider_not_found" to
                    notFoundFailure(FailureReason.ProviderNotFound),
                "failure_reason_message_not_found" to
                    notFoundFailure(FailureReason.MessageNotFound),
                "failure_reason_directory_not_found" to
                    notFoundFailure(FailureReason.DirectoryNotFound),
                "failure_reason_data_dir_forbidden" to
                    invalidArgumentFailure(FailureReason.DataDirForbidden),
                "failure_reason_workspace_not_found" to
                    notFoundFailure(FailureReason.WorkspaceNotFound),
                "failure_reason_workspace_in_use" to
                    failedPreconditionFailure(FailureReason.WorkspaceInUse),
                "failure_reason_model_not_found" to notFoundFailure(FailureReason.ModelNotFound),
                "failure_reason_session_busy" to
                    failedPreconditionFailure(FailureReason.SessionBusy),
                "failure_reason_api_key_required" to
                    failedPreconditionFailure(FailureReason.ApiKeyRequired),
                "failure_reason_endpoint_mismatch" to
                    failedPreconditionFailure(FailureReason.EndpointMismatch),
                "failure_reason_api_key_invalid" to
                    unauthenticatedFailure(FailureReason.ApiKeyInvalid),
                "failure_reason_provider_denied" to
                    permissionDeniedFailure(FailureReason.ProviderDenied),
                "failure_reason_rate_limited" to
                    resourceExhaustedFailure(FailureReason.RateLimited),
                "failure_reason_quota_exhausted" to
                    resourceExhaustedFailure(FailureReason.QuotaExhausted),
                "failure_reason_rate_or_quota" to
                    resourceExhaustedFailure(FailureReason.RateOrQuota),
                "failure_client_engine_disconnected" to engineDisconnectedFailure(),
                "failure_client_request_timeout" to requestTimeoutFailure(),
                "failure_reason_provider_unreachable" to
                    unavailableFailure(FailureReason.ProviderUnreachable),
                "failure_reason_provider_failure" to
                    unavailableFailure(FailureReason.ProviderFailure),
                "failure_reason_provider_timeout" to
                    unavailableFailure(FailureReason.ProviderTimeout),
                "failure_reason_reply_interrupted" to
                    unavailableFailure(FailureReason.ReplyInterrupted),
                GENERAL to generalFailure(),
                GENERAL to fieldFailure(emptyList()),
            )

        assertEquals(
            expected.map { (name, _) -> UiText.Resource(resource(name)) },
            expected.map { (_, failure) -> failureText(failure) },
        )
    }

    @Test
    fun everyViolationResolvesToItsRuleWithTheFieldTextAsArgument() {
        assertEquals(
            VIOLATION_CASES.map { (rule, field, _) ->
                UiText.Lines(
                    listOf(
                        UiText.Resource(resource(rule), listOf(UiText.Resource(resource(field))))
                    )
                )
            },
            VIOLATION_CASES.map { (_, _, violation) ->
                failureText(fieldFailure(listOf(violation)))
            },
        )
    }

    @Test
    fun everyFailureResourceIsResolvableByName() {
        val names = Res.allStringResources.keys

        assertTrue(
            names.containsAll(
                listOf(
                    "failure_reason_context_limit",
                    "failure_reason_provider_rejected",
                    "failure_reason_session_not_found",
                    "failure_reason_provider_not_found",
                    "failure_reason_message_not_found",
                    "failure_reason_directory_not_found",
                    "failure_reason_data_dir_forbidden",
                    "failure_reason_workspace_not_found",
                    "failure_reason_workspace_in_use",
                    "failure_reason_model_not_found",
                    "failure_reason_session_busy",
                    "failure_reason_api_key_required",
                    "failure_reason_endpoint_mismatch",
                    "failure_reason_api_key_invalid",
                    "failure_reason_provider_denied",
                    "failure_reason_rate_limited",
                    "failure_reason_quota_exhausted",
                    "failure_reason_rate_or_quota",
                    "failure_client_engine_disconnected",
                    "failure_client_request_timeout",
                    "failure_reason_provider_unreachable",
                    "failure_reason_provider_failure",
                    "failure_reason_provider_timeout",
                    "failure_reason_reply_interrupted",
                    GENERAL,
                    "failure_field_provider_identifier",
                    "failure_field_provider_base_url",
                    "failure_field_provider_api_format",
                    "failure_field_model_id",
                    "failure_field_model_param",
                    "failure_field_model_context_window",
                    "failure_field_session_title",
                    "failure_field_message_content",
                    "failure_field_model",
                    "failure_field_workspace_name",
                    "failure_field_environment_path",
                    "failure_field_environment_variable_key",
                    "failure_field_environment_variable_value",
                    "failure_rule_required",
                    "failure_rule_malformed",
                    "failure_rule_out_of_range",
                    "failure_rule_taken",
                )
            )
        )
    }

    @Test
    fun anUnsetKindOrUnknownValueFallsBackToTheGeneralText() {
        val noViolations = fieldFailure(emptyList())
        val general = UiText.Resource(resource(GENERAL))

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
                        resource("failure_rule_required"),
                        listOf(UiText.Resource(resource("failure_field_model_id"))),
                    ),
                    UiText.Resource(
                        resource("failure_rule_taken"),
                        listOf(UiText.Resource(resource("failure_field_model_id"))),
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
                        resource("failure_rule_malformed"),
                        listOf(UiText.Resource(resource("failure_field_provider_base_url"))),
                    )
                )
            ),
            fieldText(failure, Field.ProviderBaseUrl),
        )
        assertEquals(
            UiText.Lines(
                listOf(
                    UiText.Resource(
                        resource("failure_rule_taken"),
                        listOf(UiText.Resource(resource("failure_field_model_id"))),
                    )
                )
            ),
            otherNotice(failure, inline)?.text,
        )
        assertEquals(null, fieldText(failure, Field.SessionTitle))
        assertEquals(null, otherNotice(failure, inline + Field.ModelId(0)))
        assertEquals(
            UiText.Resource(resource(GENERAL)),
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
                        resource("failure_rule_required"),
                        listOf(UiText.Resource(resource("failure_field_environment_path"))),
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

private fun resource(name: String): StringResource = Res.allStringResources.getValue(name)
