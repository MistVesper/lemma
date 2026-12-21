package io.github.mistvesper.lemma.i18n

import io.github.mistvesper.gen.lemma.v1.DataLoss
import io.github.mistvesper.gen.lemma.v1.FailedPrecondition
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.FieldViolation
import io.github.mistvesper.gen.lemma.v1.Internal
import io.github.mistvesper.gen.lemma.v1.InvalidArgument
import io.github.mistvesper.gen.lemma.v1.NotFound
import io.github.mistvesper.gen.lemma.v1.PermissionDenied
import io.github.mistvesper.gen.lemma.v1.ResourceExhausted
import io.github.mistvesper.gen.lemma.v1.Unauthenticated
import io.github.mistvesper.gen.lemma.v1.Unavailable
import io.github.mistvesper.lemma.client.dataLossFailure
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
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.allStringResources
import org.jetbrains.compose.resources.StringResource

private const val GENERAL = "failure_internal_general"

private val VIOLATION_CASES =
    listOf(
        Triple(
            "failure_rule_required",
            "failure_field_provider_identifier",
            violation(
                FieldViolation.Field.FIELD_PROVIDER_IDENTIFIER,
                FieldViolation.Rule.RULE_REQUIRED,
            ),
        ),
        Triple(
            "failure_rule_malformed",
            "failure_field_provider_base_url",
            violation(
                FieldViolation.Field.FIELD_PROVIDER_BASE_URL,
                FieldViolation.Rule.RULE_MALFORMED,
            ),
        ),
        Triple(
            "failure_rule_out_of_range",
            "failure_field_model_param",
            violation(
                FieldViolation.Field.FIELD_MODEL_PARAM,
                FieldViolation.Rule.RULE_OUT_OF_RANGE,
            ),
        ),
        Triple(
            "failure_rule_taken",
            "failure_field_model_id",
            violation(FieldViolation.Field.FIELD_MODEL_ID, FieldViolation.Rule.RULE_TAKEN),
        ),
        Triple(
            "failure_rule_required",
            "failure_field_session_title",
            violation(
                FieldViolation.Field.FIELD_SESSION_TITLE,
                FieldViolation.Rule.RULE_REQUIRED,
            ),
        ),
        Triple(
            "failure_rule_required",
            "failure_field_message_content",
            violation(
                FieldViolation.Field.FIELD_MESSAGE_CONTENT,
                FieldViolation.Rule.RULE_REQUIRED,
            ),
        ),
        Triple(
            "failure_rule_required",
            "failure_field_model",
            violation(FieldViolation.Field.FIELD_MODEL, FieldViolation.Rule.RULE_REQUIRED),
        ),
    )

private val UNKNOWN_REASON_CASES =
    listOf(
        Failure.newBuilder()
            .setUnauthenticated(Unauthenticated.newBuilder().setReasonValue(999))
            .build(),
        Failure.newBuilder()
            .setPermissionDenied(PermissionDenied.newBuilder().setReasonValue(999))
            .build(),
        Failure.newBuilder()
            .setResourceExhausted(ResourceExhausted.newBuilder().setReasonValue(999))
            .build(),
        Failure.newBuilder().setUnavailable(Unavailable.newBuilder().setReasonValue(999)).build(),
    )

class FailureTextTest {

    @Test
    fun everyReasonResolvesToTheResourceOfItsName() {
        val expected =
            listOf(
                "failure_invalid_argument_context_limit" to
                    invalidArgumentFailure(InvalidArgument.Reason.REASON_CONTEXT_LIMIT),
                "failure_invalid_argument_provider_rejected" to
                    invalidArgumentFailure(InvalidArgument.Reason.REASON_PROVIDER_REJECTED),
                "failure_not_found_session" to notFoundFailure(NotFound.Resource.RESOURCE_SESSION),
                "failure_not_found_provider" to
                    notFoundFailure(NotFound.Resource.RESOURCE_PROVIDER),
                "failure_not_found_message" to notFoundFailure(NotFound.Resource.RESOURCE_MESSAGE),
                "failure_not_found_directory" to
                    notFoundFailure(NotFound.Resource.RESOURCE_DIRECTORY),
                "failure_not_found_model" to notFoundFailure(NotFound.Resource.RESOURCE_MODEL),
                "failure_failed_precondition_session_busy" to
                    failedPreconditionFailure(FailedPrecondition.Reason.REASON_SESSION_BUSY),
                "failure_failed_precondition_api_key_required" to
                    failedPreconditionFailure(FailedPrecondition.Reason.REASON_API_KEY_REQUIRED),
                "failure_failed_precondition_endpoint_mismatch" to
                    failedPreconditionFailure(FailedPrecondition.Reason.REASON_ENDPOINT_MISMATCH),
                "failure_unauthenticated_api_key_invalid" to
                    unauthenticatedFailure(Unauthenticated.Reason.REASON_API_KEY_INVALID),
                "failure_permission_denied_provider_denied" to
                    permissionDeniedFailure(PermissionDenied.Reason.REASON_PROVIDER_DENIED),
                "failure_resource_exhausted_rate_limited" to
                    resourceExhaustedFailure(ResourceExhausted.Reason.REASON_RATE_LIMITED),
                "failure_resource_exhausted_quota_exhausted" to
                    resourceExhaustedFailure(ResourceExhausted.Reason.REASON_QUOTA_EXHAUSTED),
                "failure_resource_exhausted_rate_or_quota" to
                    resourceExhaustedFailure(ResourceExhausted.Reason.REASON_RATE_OR_QUOTA),
                "failure_unavailable_engine_disconnected" to engineDisconnectedFailure(),
                "failure_unavailable_request_timeout" to requestTimeoutFailure(),
                "failure_unavailable_provider_unreachable" to
                    unavailableFailure(Unavailable.Reason.REASON_PROVIDER_UNREACHABLE),
                "failure_unavailable_provider_failure" to
                    unavailableFailure(Unavailable.Reason.REASON_PROVIDER_FAILURE),
                "failure_unavailable_provider_timeout" to
                    unavailableFailure(Unavailable.Reason.REASON_PROVIDER_TIMEOUT),
                "failure_unavailable_reply_interrupted" to
                    unavailableFailure(Unavailable.Reason.REASON_REPLY_INTERRUPTED),
                "failure_data_loss_api_key_unreadable" to
                    dataLossFailure(DataLoss.Reason.REASON_API_KEY_UNREADABLE),
                GENERAL to generalFailure(),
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
                    "failure_invalid_argument_context_limit",
                    "failure_invalid_argument_provider_rejected",
                    "failure_not_found_session",
                    "failure_not_found_provider",
                    "failure_not_found_message",
                    "failure_not_found_directory",
                    "failure_not_found_model",
                    "failure_failed_precondition_session_busy",
                    "failure_failed_precondition_api_key_required",
                    "failure_failed_precondition_endpoint_mismatch",
                    "failure_unauthenticated_api_key_invalid",
                    "failure_permission_denied_provider_denied",
                    "failure_resource_exhausted_rate_limited",
                    "failure_resource_exhausted_quota_exhausted",
                    "failure_resource_exhausted_rate_or_quota",
                    "failure_unavailable_engine_disconnected",
                    "failure_unavailable_request_timeout",
                    "failure_unavailable_provider_unreachable",
                    "failure_unavailable_provider_failure",
                    "failure_unavailable_provider_timeout",
                    "failure_unavailable_reply_interrupted",
                    "failure_data_loss_api_key_unreadable",
                    GENERAL,
                    "failure_field_provider_identifier",
                    "failure_field_provider_base_url",
                    "failure_field_model_id",
                    "failure_field_model_param",
                    "failure_field_session_title",
                    "failure_field_message_content",
                    "failure_field_model",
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
        val unset = Failure.newBuilder().setDetail("raw").build()
        val unknownReason =
            Failure.newBuilder().setNotFound(NotFound.newBuilder().setResourceValue(999)).build()
        val unknownRule =
            fieldFailure(
                listOf(
                    FieldViolation.newBuilder()
                        .setField(FieldViolation.Field.FIELD_MODEL)
                        .setRuleValue(999)
                        .build()
                )
            )
        val unknownField =
            fieldFailure(
                listOf(
                    FieldViolation.newBuilder()
                        .setFieldValue(999)
                        .setRule(FieldViolation.Rule.RULE_REQUIRED)
                        .build()
                )
            )
        val unspecified = notFoundFailure(NotFound.Resource.RESOURCE_UNSPECIFIED)
        val unspecifiedArgument =
            Failure.newBuilder()
                .setInvalidArgument(
                    InvalidArgument.newBuilder()
                        .setReason(InvalidArgument.Reason.REASON_UNSPECIFIED)
                )
                .build()
        val unknownInternalReason =
            Failure.newBuilder().setInternal(Internal.newBuilder().setReasonValue(999)).build()

        val general = UiText.Resource(resource(GENERAL))
        val generalLine = UiText.Lines(listOf(general))
        val cases =
            listOf(
                unset,
                unknownReason,
                unknownRule,
                unknownField,
                unspecified,
                unspecifiedArgument,
                unknownInternalReason,
            ) + UNKNOWN_REASON_CASES

        assertEquals(
            listOf(general, general, generalLine, generalLine, general, general, general) +
                List(UNKNOWN_REASON_CASES.size) { general },
            cases.map(::failureText),
        )
    }

    @Test
    fun aFailureWithoutInlineFieldsKeepsEveryViolationAsItsOwnLine() {
        val violations =
            listOf(
                violation(FieldViolation.Field.FIELD_MODEL_ID, FieldViolation.Rule.RULE_REQUIRED),
                violation(FieldViolation.Field.FIELD_MODEL_ID, FieldViolation.Rule.RULE_TAKEN),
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
                    violation(
                        FieldViolation.Field.FIELD_PROVIDER_BASE_URL,
                        FieldViolation.Rule.RULE_MALFORMED,
                    ),
                    violation(FieldViolation.Field.FIELD_MODEL_ID, FieldViolation.Rule.RULE_TAKEN),
                )
            )
        val inline = setOf(FieldViolation.Field.FIELD_PROVIDER_BASE_URL)

        assertEquals(
            UiText.Lines(
                listOf(
                    UiText.Resource(
                        resource("failure_rule_malformed"),
                        listOf(UiText.Resource(resource("failure_field_provider_base_url"))),
                    )
                )
            ),
            fieldText(failure, FieldViolation.Field.FIELD_PROVIDER_BASE_URL),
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
            otherText(failure, inline),
        )
        assertEquals(null, fieldText(failure, FieldViolation.Field.FIELD_SESSION_TITLE))
        assertEquals(null, otherText(failure, inline + FieldViolation.Field.FIELD_MODEL_ID))
        assertEquals(
            UiText.Resource(resource(GENERAL)),
            otherText(generalFailure(), inline),
        )
    }
}

private fun resource(name: String): StringResource = Res.allStringResources.getValue(name)
