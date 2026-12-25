package io.github.mistvesper.lemma.ui.agent

import androidx.annotation.StringRes
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.surface.TreeRow
import io.github.mistvesper.lemma.surface.TreeRowKind

/** Which rows the session tree sheet lists, named by [label]. */
internal enum class TreeFilter(@StringRes val label: Int) {
    All(R.string.session_tree_filter_all),
    Questions(R.string.session_tree_filter_questions),
    Labeled(R.string.session_tree_filter_labeled);

    /** Whether [row] passes this filter and its [title] or label contains [query], in any case. */
    fun shows(row: TreeRow, title: String, query: String): Boolean =
        when (this) {
            All -> true
            Questions -> row.kind == TreeRowKind.QUESTION
            Labeled -> row.label != null
        } &&
            (title.contains(query, ignoreCase = true) ||
                row.label.orEmpty().contains(query, ignoreCase = true))
}
