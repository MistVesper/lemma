package io.github.mistvesper.lemma.ui.environment

import io.github.mistvesper.lemma.i18n.UiText

/** One editable directory of the extra `PATH`; [error] is what the last save reported for it. */
internal data class PathRow(val id: Int, val path: String, val error: UiText?)

/** One editable variable; the errors are what the last save reported for its name and value. */
internal data class VariableRow(
    val id: Int,
    val key: String,
    val value: String,
    val keyError: UiText?,
    val valueError: UiText?,
)
