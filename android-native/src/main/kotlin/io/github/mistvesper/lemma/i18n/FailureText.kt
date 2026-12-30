package io.github.mistvesper.lemma.i18n

import androidx.annotation.StringRes
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.client.detail
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.FieldViolation
import io.github.mistvesper.lemma.surface.ClientFailure

/** [failure] as the notice a spot that displays one text shows. */
fun failureNotice(failure: ClientFailure): FailureNotice =
    FailureNotice(failureText(failure), failure.detail)

/** The localized text of [failure]: one line per field violation, else the text of its reason. */
fun failureText(failure: ClientFailure): UiText =
    when (failure) {
        ClientFailure.EngineDisconnected ->
            UiText.Resource(R.string.failure_client_engine_disconnected)
        ClientFailure.RequestTimeout -> UiText.Resource(R.string.failure_client_request_timeout)
        is ClientFailure.Answered -> reasonText(failure.v1.reason)
    }

/** The localized text of the violations [failure] names for [field]; null when it names none. */
fun fieldText(failure: ClientFailure, field: Field): UiText? {
    val named = violations(failure).filter { it.field == field }
    return if (named.isEmpty()) null else lines(named)
}

/** [failure] as a notice apart from the violations of [inline]; null when none is left. */
fun otherNotice(failure: ClientFailure, inline: Set<Field>): FailureNotice? {
    val violations = violations(failure)
    if (violations.isEmpty()) return failureNotice(failure)
    val rest = violations.filterNot { it.field in inline }
    return if (rest.isEmpty()) null else FailureNotice(lines(rest), failure.detail)
}

private fun violations(failure: ClientFailure): List<FieldViolation> {
    if (failure !is ClientFailure.Answered) return emptyList()
    val reason = failure.v1.reason
    return if (reason is FailureReason.InvalidFields) reason.v1 else emptyList()
}

private fun lines(violations: List<FieldViolation>): UiText =
    UiText.Lines(violations.map(::violationText))

private fun violationText(violation: FieldViolation): UiText =
    UiText.Resource(ruleId(violation.rule), listOf(UiText.Resource(fieldId(violation.field))))

@StringRes
private fun ruleId(rule: FieldRule): Int =
    when (rule) {
        FieldRule.REQUIRED -> R.string.failure_rule_required
        FieldRule.MALFORMED -> R.string.failure_rule_malformed
        FieldRule.OUT_OF_RANGE -> R.string.failure_rule_out_of_range
        FieldRule.TAKEN -> R.string.failure_rule_taken
    }

@StringRes
private fun fieldId(field: Field): Int =
    when (field) {
        Field.ProviderIdentifier -> R.string.failure_field_provider_identifier
        Field.ProviderBaseUrl -> R.string.failure_field_provider_base_url
        is Field.ModelId -> R.string.failure_field_model_id
        is Field.ModelParam -> R.string.failure_field_model_param
        is Field.ModelContextWindow -> R.string.failure_field_model_context_window
        Field.SessionTitle -> R.string.failure_field_session_title
        Field.MessageContent -> R.string.failure_field_message_content
        Field.Model -> R.string.failure_field_model
        Field.WorkspaceName -> R.string.failure_field_workspace_name
        Field.EnvironmentShell -> R.string.failure_field_environment_shell
        is Field.EnvironmentPath -> R.string.failure_field_environment_path
        is Field.EnvironmentVariableKey -> R.string.failure_field_environment_variable_key
        is Field.EnvironmentVariableValue -> R.string.failure_field_environment_variable_value
    }

private fun reasonText(reason: FailureReason): UiText =
    when (reason) {
        is FailureReason.InvalidFields -> lines(reason.v1)
        FailureReason.ContextLimit -> UiText.Resource(R.string.failure_reason_context_limit)
        FailureReason.ProviderRejected -> UiText.Resource(R.string.failure_reason_provider_rejected)
        FailureReason.SessionNotFound -> UiText.Resource(R.string.failure_reason_session_not_found)
        FailureReason.ProviderNotFound ->
            UiText.Resource(R.string.failure_reason_provider_not_found)
        FailureReason.MessageNotFound -> UiText.Resource(R.string.failure_reason_message_not_found)
        FailureReason.DirectoryNotFound ->
            UiText.Resource(R.string.failure_reason_directory_not_found)
        FailureReason.DataDirForbidden ->
            UiText.Resource(R.string.failure_reason_data_dir_forbidden)
        FailureReason.WorkspaceNotFound ->
            UiText.Resource(R.string.failure_reason_workspace_not_found)
        FailureReason.WorkspaceInUse -> UiText.Resource(R.string.failure_reason_workspace_in_use)
        FailureReason.ModelNotFound -> UiText.Resource(R.string.failure_reason_model_not_found)
        FailureReason.SessionBusy -> UiText.Resource(R.string.failure_reason_session_busy)
        FailureReason.SessionControlledElsewhere ->
            UiText.Resource(R.string.failure_reason_session_controlled_elsewhere)
        FailureReason.ApiKeyRequired -> UiText.Resource(R.string.failure_reason_api_key_required)
        FailureReason.EndpointMismatch -> UiText.Resource(R.string.failure_reason_endpoint_mismatch)
        FailureReason.ApiKeyInvalid -> UiText.Resource(R.string.failure_reason_api_key_invalid)
        FailureReason.ProviderDenied -> UiText.Resource(R.string.failure_reason_provider_denied)
        FailureReason.RateLimited -> UiText.Resource(R.string.failure_reason_rate_limited)
        FailureReason.QuotaExhausted -> UiText.Resource(R.string.failure_reason_quota_exhausted)
        FailureReason.RateOrQuota -> UiText.Resource(R.string.failure_reason_rate_or_quota)
        FailureReason.ProviderUnreachable ->
            UiText.Resource(R.string.failure_reason_provider_unreachable)
        FailureReason.ProviderFailure -> UiText.Resource(R.string.failure_reason_provider_failure)
        FailureReason.ProviderTimeout -> UiText.Resource(R.string.failure_reason_provider_timeout)
        FailureReason.ReplyInterrupted -> UiText.Resource(R.string.failure_reason_reply_interrupted)
        FailureReason.Internal -> UiText.Resource(R.string.failure_reason_internal)
    }
