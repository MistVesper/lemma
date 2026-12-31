package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldViolation
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.i18n.failureText
import io.github.mistvesper.lemma.surface.ClientFailure

/** The zero-based model row index named by [FieldViolation.field], or null for other fields. */
internal fun FieldViolation.modelIndex(): Int? =
    when (val target = field) {
        is Field.ModelId -> target.modelIndex
        is Field.ModelContextWindow -> target.modelIndex
        is Field.ModelParam -> target.modelIndex
        Field.ProviderIdentifier,
        Field.ProviderBaseUrl,
        Field.SessionTitle,
        Field.MessageContent,
        Field.Model,
        Field.WorkspaceName,
        Field.EnvironmentShell,
        is Field.EnvironmentPath,
        is Field.EnvironmentVariableKey,
        is Field.EnvironmentVariableValue -> null
    }

/** Localized violation messages [failure] names for model row [modelIndex]. */
internal fun modelRowViolations(failure: ClientFailure?, modelIndex: Int): List<UiText> {
    val violations = invalidFieldViolations(failure).filter { it.modelIndex() == modelIndex }
    return violations.map { singleViolationText(it) }
}

/**
 * Violations in [failure] that are not displayed under any visible row in [visibleIndices], or null
 * when none remain.
 */
internal fun listModelFailureNotice(
    failure: ClientFailure?,
    visibleIndices: Set<Int>,
): FailureNotice? {
    val current = failure ?: return null
    val remaining = invalidFieldViolations(current).filterNot { it.modelIndex() in visibleIndices }
    return if (remaining.isEmpty()) {
        null
    } else {
        val detail = (current as? ClientFailure.Answered)?.v1?.detail.orEmpty()
        FailureNotice(UiText.Lines(remaining.map(::singleViolationText)), detail)
    }
}

private fun invalidFieldViolations(failure: ClientFailure?): List<FieldViolation> {
    val answered = failure as? ClientFailure.Answered ?: return emptyList()
    val invalid = answered.v1.reason as? FailureReason.InvalidFields ?: return emptyList()
    return invalid.v1
}

private fun singleViolationText(violation: FieldViolation): UiText =
    failureText(
        ClientFailure.Answered(
            io.github.mistvesper.lemma.core.Failure(
                FailureReason.InvalidFields(listOf(violation)),
                "",
            )
        )
    )
