package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.surface.TreeRow
import io.github.mistvesper.lemma.surface.TreeRowKind
import io.github.mistvesper.lemma.surface.TreeTitle
import kotlin.test.Test
import kotlin.test.assertEquals

class TreeFilterTest {

    private val question =
        TreeRow(
            id = "q1",
            kind = TreeRowKind.QUESTION,
            title = TreeTitle.Text("Plan"),
            label = null,
            model = null,
            createdAt = 0L,
            rails = emptyList(),
            hasTopSpine = false,
            onPath = true,
            isLeaf = false,
        )
    private val reply =
        question.copy(
            id = "a1",
            kind = TreeRowKind.ANSWER,
            title = TreeTitle.Text("Done"),
            label = "Keep",
            isLeaf = true,
        )

    private fun shown(filter: TreeFilter, query: String = "") =
        listOf(question, reply).filter {
            filter.shows(it, (it.title as TreeTitle.Text).v1, query)
        }

    @Test
    fun filtersKeepAllRowsQuestionsOrLabeledRows() {
        assertEquals(listOf(question, reply), shown(TreeFilter.All))
        assertEquals(listOf(question), shown(TreeFilter.Questions))
        assertEquals(listOf(reply), shown(TreeFilter.Labeled))
    }

    @Test
    fun aQueryMatchesTheTitleOrTheLabelInAnyCase() {
        assertEquals(listOf(question), shown(TreeFilter.All, "plan"))
        assertEquals(listOf(reply), shown(TreeFilter.All, "KEEP"))
        assertEquals(emptyList(), shown(TreeFilter.All, "nothing"))
    }
}
