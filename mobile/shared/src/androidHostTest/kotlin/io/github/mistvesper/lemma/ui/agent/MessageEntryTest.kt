package io.github.mistvesper.lemma.ui.agent

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class MessageEntryTest {

    private val call = UiToolCall("c1", "bash", """{"command":"date"}""", running = false)
    private val orphan = UiMessage("a0", MessageRole.Assistant, listOf(UiBlock.Text("Hello")))
    private val question = UiMessage("q1", MessageRole.User, listOf(UiBlock.Text("Day?")))
    private val first = UiMessage("a1", MessageRole.Assistant, listOf(call))
    private val second = UiMessage("a2", MessageRole.Assistant, listOf(UiBlock.Text("Friday")))
    private val followUp = UiMessage("q2", MessageRole.User, listOf(UiBlock.Text("Sure?")))

    @Test
    fun eachQuestionIsFollowedByOneReplyOfTheMessagesThatAnswerIt() {
        val entries = listOf(orphan, question, first, second, followUp).toEntries()

        assertEquals(
            listOf(
                MessageEntry.Reply(null, listOf(orphan)),
                MessageEntry.Question(question),
                MessageEntry.Reply("q1", listOf(first, second)),
                MessageEntry.Question(followUp),
            ),
            entries,
        )
        assertEquals(listOf("a0", "q1", "q1:reply", "q2"), entries.map { it.key })
    }

    @Test
    fun aStepIsFoundAmongAllReplies() {
        val entries = listOf(question, first, second).toEntries()

        assertEquals("date", entries.findStep("c1")?.argument)
        assertNull(entries.findStep("missing"))
    }
}
