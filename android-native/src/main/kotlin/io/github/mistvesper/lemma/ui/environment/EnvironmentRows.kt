package io.github.mistvesper.lemma.ui.environment

import io.github.mistvesper.lemma.i18n.UiText

/**
 * One editable directory of the extra `PATH`; [stored] tells whether the engine stored the row
 * before, and [error] is what the last save reported for it.
 */
internal data class PathRow(
    val id: Int,
    val stored: Boolean,
    val path: String,
    val error: UiText?,
) {
    /** Whether the row was added and never filled in, which leaves it out of a save. */
    val isBlank: Boolean
        get() = !stored && path.isBlank()
}

/**
 * One editable variable, with the same [stored]; the errors are what the last save reported for its
 * name and value.
 */
internal data class VariableRow(
    val id: Int,
    val stored: Boolean,
    val key: String,
    val value: String,
    val keyError: UiText?,
    val valueError: UiText?,
) {
    /** Whether the row was added and never filled in, which leaves it out of a save. */
    val isBlank: Boolean
        get() = !stored && key.isBlank() && value.isEmpty()
}
