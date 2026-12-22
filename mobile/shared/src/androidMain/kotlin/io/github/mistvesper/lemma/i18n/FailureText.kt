package io.github.mistvesper.lemma.i18n

import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.FieldViolation
import io.github.mistvesper.gen.lemma.v1.InvalidArgument
import io.github.mistvesper.gen.lemma.v1.Unavailable
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.allStringResources
import org.jetbrains.compose.resources.StringResource

private const val GENERAL_NAME = "failure_reason_internal"

/** A failure to show: its localized [text] and the raw [detail] a copy action offers. */
data class FailureNotice(val text: UiText, val detail: String)

/** [failure] as the notice a spot that displays one text shows. */
fun failureNotice(failure: Failure): FailureNotice =
    FailureNotice(failureText(failure), failure.detail)

/** The localized text of [failure]: one line per field violation, else the text of its reason. */
fun failureText(failure: Failure): UiText {
    val violations = violations(failure)
    return if (violations.isEmpty()) reasonText(failure) else lines(violations)
}

/** The localized text of the violations [failure] names for [field]; null when it names none. */
fun fieldText(failure: Failure, field: FieldViolation.Field): UiText? {
    val named = violations(failure).filter { it.field == field }
    return if (named.isEmpty()) null else lines(named)
}

/**
 * The localized text of [failure] apart from the violations of [inline]; null when none is left.
 */
fun otherText(failure: Failure, inline: Set<FieldViolation.Field>): UiText? {
    val violations = violations(failure)
    if (violations.isEmpty()) return reasonText(failure)
    val rest = violations.filterNot { it.field in inline }
    return if (rest.isEmpty()) null else lines(rest)
}

private fun violations(failure: Failure): List<FieldViolation> {
    if (failure.kindCase != Failure.KindCase.INVALID_ARGUMENT) return emptyList()
    val argument = failure.invalidArgument
    return if (argument.reason == InvalidArgument.Reason.REASON_FIELD) argument.fieldsList
    else emptyList()
}

private fun lines(violations: List<FieldViolation>): UiText =
    UiText.Lines(violations.map(::violationText))

private fun violationText(violation: FieldViolation): UiText {
    val rule = resourceOrNull(name("rule", violation.rule.name, "RULE_"))
    val field = resourceOrNull(name("field", violation.field.name, "FIELD_"))
    if (rule == null || field == null) return UiText.Resource(general())
    return UiText.Resource(rule, listOf(UiText.Resource(field)))
}

private fun reasonText(failure: Failure): UiText = UiText.Resource(resource(reasonName(failure)))

private fun reasonName(failure: Failure): String =
    when (failure.kindCase) {
        Failure.KindCase.INVALID_ARGUMENT ->
            name("reason", failure.invalidArgument.reason.name, "REASON_")
        Failure.KindCase.NOT_FOUND ->
            name("reason", "${failure.notFound.resource.name}_NOT_FOUND", "RESOURCE_")
        Failure.KindCase.FAILED_PRECONDITION ->
            name("reason", failure.failedPrecondition.reason.name, "REASON_")
        Failure.KindCase.UNAUTHENTICATED ->
            name("reason", failure.unauthenticated.reason.name, "REASON_")
        Failure.KindCase.PERMISSION_DENIED ->
            name("reason", failure.permissionDenied.reason.name, "REASON_")
        Failure.KindCase.RESOURCE_EXHAUSTED ->
            name("reason", failure.resourceExhausted.reason.name, "REASON_")
        Failure.KindCase.UNAVAILABLE -> unavailableName(failure.unavailable.reason)
        Failure.KindCase.DATA_LOSS,
        Failure.KindCase.INTERNAL,
        Failure.KindCase.KIND_NOT_SET -> GENERAL_NAME
    }

private fun unavailableName(reason: Unavailable.Reason): String {
    val clientOnly =
        reason == Unavailable.Reason.REASON_ENGINE_DISCONNECTED ||
            reason == Unavailable.Reason.REASON_REQUEST_TIMEOUT
    return name(if (clientOnly) "client" else "reason", reason.name, "REASON_")
}

private fun name(group: String, value: String, prefix: String): String =
    "failure_${group}_${value.removePrefix(prefix).lowercase()}"

private fun resource(name: String): StringResource = resourceOrNull(name) ?: general()

private fun resourceOrNull(name: String): StringResource? = Res.allStringResources[name]

private fun general(): StringResource = Res.allStringResources.getValue(GENERAL_NAME)
