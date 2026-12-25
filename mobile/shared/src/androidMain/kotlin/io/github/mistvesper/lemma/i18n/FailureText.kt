package io.github.mistvesper.lemma.i18n

import io.github.mistvesper.lemma.client.detail
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.FieldViolation
import io.github.mistvesper.lemma.surface.ClientFailure
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.allStringResources
import org.jetbrains.compose.resources.StringResource

private const val GENERAL_NAME = "failure_reason_internal"

/** A failure to show: its localized [text] and the raw [detail] a copy action offers. */
data class FailureNotice(val text: UiText, val detail: String)

/** [failure] as the notice a spot that displays one text shows. */
fun failureNotice(failure: ClientFailure): FailureNotice =
    FailureNotice(failureText(failure), failure.detail)

/** The localized text of [failure]: one line per field violation, else the text of its reason. */
fun failureText(failure: ClientFailure): UiText {
    val violations = violations(failure)
    return if (violations.isEmpty()) reasonText(failure) else lines(violations)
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

private fun violationText(violation: FieldViolation): UiText {
    val rule = resourceOrNull(ruleName(violation.rule))
    val field = resourceOrNull(fieldName(violation.field))
    if (rule == null || field == null) return UiText.Resource(general())
    return UiText.Resource(rule, listOf(UiText.Resource(field)))
}

private fun ruleName(rule: FieldRule): String = "failure_rule_${rule.name.lowercase()}"

private fun fieldName(field: Field): String =
    when (field) {
        Field.ProviderIdentifier -> "failure_field_provider_identifier"
        Field.ProviderBaseUrl -> "failure_field_provider_base_url"
        Field.ProviderApiFormat -> "failure_field_provider_api_format"
        is Field.ModelId -> "failure_field_model_id"
        is Field.ModelParam -> "failure_field_model_param"
        is Field.ModelContextWindow -> "failure_field_model_context_window"
        Field.SessionTitle -> "failure_field_session_title"
        Field.MessageContent -> "failure_field_message_content"
        Field.Model -> "failure_field_model"
        Field.WorkspaceName -> "failure_field_workspace_name"
        is Field.EnvironmentPath -> "failure_field_environment_path"
        is Field.EnvironmentVariableKey -> "failure_field_environment_variable_key"
        is Field.EnvironmentVariableValue -> "failure_field_environment_variable_value"
    }

private fun reasonText(failure: ClientFailure): UiText =
    UiText.Resource(resource(reasonName(failure)))

private fun reasonName(failure: ClientFailure): String =
    when (failure) {
        ClientFailure.EngineDisconnected -> "failure_client_engine_disconnected"
        ClientFailure.RequestTimeout -> "failure_client_request_timeout"
        is ClientFailure.Answered -> reasonName(failure.v1.reason)
    }

private fun reasonName(reason: FailureReason): String =
    when (reason) {
        is FailureReason.InvalidFields -> GENERAL_NAME
        FailureReason.ContextLimit -> "failure_reason_context_limit"
        FailureReason.ProviderRejected -> "failure_reason_provider_rejected"
        FailureReason.SessionNotFound -> "failure_reason_session_not_found"
        FailureReason.ProviderNotFound -> "failure_reason_provider_not_found"
        FailureReason.MessageNotFound -> "failure_reason_message_not_found"
        FailureReason.DirectoryNotFound -> "failure_reason_directory_not_found"
        FailureReason.DataDirForbidden -> "failure_reason_data_dir_forbidden"
        FailureReason.WorkspaceNotFound -> "failure_reason_workspace_not_found"
        FailureReason.WorkspaceInUse -> "failure_reason_workspace_in_use"
        FailureReason.ModelNotFound -> "failure_reason_model_not_found"
        FailureReason.SessionBusy -> "failure_reason_session_busy"
        FailureReason.SessionControlledElsewhere -> "failure_reason_session_controlled_elsewhere"
        FailureReason.ApiKeyRequired -> "failure_reason_api_key_required"
        FailureReason.EndpointMismatch -> "failure_reason_endpoint_mismatch"
        FailureReason.ApiKeyInvalid -> "failure_reason_api_key_invalid"
        FailureReason.ProviderDenied -> "failure_reason_provider_denied"
        FailureReason.RateLimited -> "failure_reason_rate_limited"
        FailureReason.QuotaExhausted -> "failure_reason_quota_exhausted"
        FailureReason.RateOrQuota -> "failure_reason_rate_or_quota"
        FailureReason.ProviderUnreachable -> "failure_reason_provider_unreachable"
        FailureReason.ProviderFailure -> "failure_reason_provider_failure"
        FailureReason.ProviderTimeout -> "failure_reason_provider_timeout"
        FailureReason.ReplyInterrupted -> "failure_reason_reply_interrupted"
        FailureReason.Internal -> GENERAL_NAME
    }

private fun resource(name: String): StringResource = resourceOrNull(name) ?: general()

private fun resourceOrNull(name: String): StringResource? = Res.allStringResources[name]

private fun general(): StringResource = Res.allStringResources.getValue(GENERAL_NAME)
