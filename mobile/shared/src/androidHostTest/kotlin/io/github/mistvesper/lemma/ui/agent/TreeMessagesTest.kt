package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.MessageStatus
import io.github.mistvesper.lemma.ui.agent.MessageRole.Assistant
import io.github.mistvesper.lemma.ui.agent.MessageRole.User
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class TreeMessagesTest {

    private fun message(
        id: String,
        role: MessageRole,
        parentId: String? = null,
        status: MessageStatus = MessageStatus.Done,
    ) =
        UiMessage(
            id,
            role,
            blocks = listOf(UiBlock.Text(id)),
            status = status,
            parentId = parentId,
        )

    private val q1 = message("q1", User)
    private val a1 = message("a1", Assistant, "q1")
    private val q2 = message("q2", User, "a1").copy(createdAt = 2_000L)
    private val a2 = message("a2", Assistant, "q2").copy(providerId = "openai", model = "gpt-4o")
    private val q3 = message("q3", User, "a1")
    private val a3 = message("a3", Assistant, "q3")
    private val tree = listOf(q1, a1, q2, a2, q3, a3)

    @Test
    fun theActivePathWalksFromTheLeafToTheRootOldestFirst() {
        assertEquals(listOf(q1, a1, q2, a2), tree.activePath("a2"))
        assertEquals(listOf(q1, a1, q3, a3), tree.activePath("a3"))
    }

    @Test
    fun theActivePathStopsAtMissingMessagesAndCycles() {
        val orphan = message("orphan", Assistant, "missing")
        val c1 = message("c1", User, "c2")
        val c2 = message("c2", Assistant, "c1")
        val messages = listOf(q1, orphan, c1, c2)

        assertEquals(emptyList(), messages.activePath(null))
        assertEquals(emptyList(), messages.activePath("unknown"))
        assertEquals(listOf(orphan), messages.activePath("orphan"))
        assertEquals(listOf(c1, c2), messages.activePath("c2"))
    }

    @Test
    fun droppingDescendantsKeepsTheMessageAndOtherBranches() {
        assertEquals(listOf(q1, a1, q2, q3, a3), tree.withoutDescendantsOf("q2"))
        assertEquals(listOf(q1, a1), tree.withoutDescendantsOf("a1"))
    }

    @Test
    fun prepareRunningTurnReplacesDescendantsOnPathOrKeepsTreeWhenOffPath() {
        val onPath = tree.prepareRunningTurn(leafId = "a2", activeMessageId = "q2", "local-0")
        assertEquals("local-0", onPath.leafId)
        assertEquals("local-0", onPath.replyId)
        assertEquals(2_000L, onPath.startedAt)
        assertEquals("openai" to "gpt-4o", onPath.tree.last().let { it.providerId to it.model })

        val withoutAssistant =
            listOf(q1).prepareRunningTurn(leafId = "q1", activeMessageId = "q1", "local-1")
        assertNull(withoutAssistant.startedAt)
        assertEquals("" to "", withoutAssistant.tree.last().let { it.providerId to it.model })

        val offPath = tree.prepareRunningTurn(leafId = null, activeMessageId = "q9", "local-2")
        assertEquals(tree, offPath.tree)
        assertNull(offPath.leafId)
        assertEquals("", offPath.replyId)
        assertNull(offPath.startedAt)
    }
}
