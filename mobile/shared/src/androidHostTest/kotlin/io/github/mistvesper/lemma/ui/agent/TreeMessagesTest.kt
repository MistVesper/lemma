package io.github.mistvesper.lemma.ui.agent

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
        status: UiMessageStatus = UiMessageStatus.Done,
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
    fun droppingDescendantsAndUpsertingByIdKeepMessageIdsUnique() {
        assertEquals(listOf(q1, a1, q2, q3, a3), tree.withoutDescendantsOf("q2"))
        assertEquals(listOf(q1, a1), tree.withoutDescendantsOf("a1"))

        val updated = listOf(q1, a1).upsertById(a1.copy(label = "pin"))
        assertEquals(listOf("q1", "a1"), updated.map { it.id })
        assertEquals("pin", updated[1].label)

        val appended = listOf(q1).upsertById(a1)
        assertEquals(listOf(q1, a1), appended)

        assertEquals(listOf(q1, a1), listOf(q1, a1).mergeById(emptyList()))
        val merged = listOf(q1, a1).mergeById(listOf(a1.copy(label = "m"), q2))
        assertEquals(listOf("q1", "a1", "q2"), merged.map { it.id })
        assertEquals("m", merged[1].label)
    }

    @Test
    fun prepareRunningTurnSeparatesSettledPrefixFromLiveTurnMessages() {
        val onPath = tree.prepareRunningTurn(leafId = "a2", activeMessageId = "q2", "local-0")
        assertEquals(listOf("q1", "a1", "q3", "a3"), onPath.settledTree.map { it.id })
        assertEquals("a1", onPath.settledLeafId)
        assertEquals(listOf("q2", "local-0"), onPath.liveMessages.map { it.id })
        assertEquals("local-0", onPath.replyId)
        assertEquals(2_000L, onPath.startedAt)
        assertEquals(
            "openai" to "gpt-4o",
            onPath.liveMessages.last().let { it.providerId to it.model },
        )

        val withoutAssistant =
            listOf(q1).prepareRunningTurn(leafId = "q1", activeMessageId = "q1", "local-1")
        assertNull(withoutAssistant.startedAt)
        assertEquals(
            "" to "",
            withoutAssistant.liveMessages.last().let { it.providerId to it.model },
        )

        val missingUser = tree.prepareRunningTurn(leafId = "a1", activeMessageId = "q9", "local-2")
        assertEquals(tree, missingUser.settledTree)
        assertEquals("a1", missingUser.settledLeafId)
        assertEquals(listOf("q9", "local-2"), missingUser.liveMessages.map { it.id })
        assertNull(missingUser.startedAt)
    }
}
