package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.stepStarted
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotSame
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue

class ConversationTest {

    private val tree =
        listOf(
            askOf("q1"),
            stepOf("a1", "q1", callOf("c1")),
            resultOf("t1", "a1", "c1"),
            stepOf("a2", "t1", textOf("Done")),
            askOf("q2", "a2"),
            stepOf("a3", "q2", textOf("Again")),
        )
    private val byId = tree.associateBy { it.id }

    @Test
    fun theActivePathWalksParentsFromTheLeafLookingUpPartialMessagesFirst() {
        val partial = tree.last().copy { blocks.clear() }
        val loop = listOf(askOf("x", "y"), askOf("y", "x")).associateBy { it.id }

        assertEquals(
            listOf("q1", "a1", "t1", "a2", "q2", "a3"),
            activePath(byId, emptyList(), "a3").map { it.id },
        )
        assertSame(partial, activePath(byId, listOf(partial), "a3").last())
        assertEquals(emptyList(), activePath(byId, emptyList(), null))
        assertEquals(listOf("q2", "a3"), activePath(byId - "a2", emptyList(), "a3").map { it.id })
        assertEquals(listOf("y", "x"), activePath(loop, emptyList(), "x").map { it.id })
    }

    @Test
    fun theTreeMarksTheSettledMessageNearestTheLeafOfARun() {
        val asked = userMessage("q3", "a3", "More", null)
        val step =
            assistantStep(
                stepStarted {
                    messageId = "a4"
                    parentId = "q3"
                },
                null,
            )

        assertEquals(
            listOf("a3", "a3", null),
            listOf(
                settledLeafId("a4", listOf(asked, step)),
                settledLeafId("a3", listOf(asked, step)),
                settledLeafId("q0", listOf(userMessage("q0", null, "", null))),
            ),
        )
    }

    @Test
    fun turnsSplitAtQuestionsAndTheOpenTurnIsLive() {
        val builder = ConversationBuilder()

        val closed = builder.build(tree, "a3", null)
        val running = builder.build(tree, "a3", openLive(emptyList()))
        val drained = builder.build(tree, "a3", openLive(emptyList()).copy(turnOpen = false))

        assertEquals(listOf("q1", "q1:reply", "q2", "q2:reply"), closed.settled.map { it.key })
        assertEquals(emptyList(), closed.live)
        val reply = closed.settled[1] as MessageEntry.Reply
        assertEquals(listOf("a1", "t1", "a2"), reply.items.map { it.id })
        assertSame(tree[3], reply.finalReply)
        assertFalse(reply.open)
        assertEquals(listOf("q1", "q1:reply"), running.settled.map { it.key })
        assertEquals(listOf("q2", "q2:reply"), running.live.map { it.key })
        assertTrue((running.live[1] as MessageEntry.Reply).open)
        assertEquals(4, drained.settled.size)
        assertEquals(tree, drained.path)
    }

    @Test
    fun anOpenTurnShowsAnEmptyReplyWhileAClosedQuestionShowsNone() {
        val builder = ConversationBuilder()
        val asked = userMessage("q3", "a3", "More", null)

        val open = builder.build(tree, "q3", openLive(listOf(asked)))
        val unanswered = builder.build(tree + asked, "q3", null)

        assertEquals(listOf("q3", "q3:reply"), open.live.map { it.key })
        val reply = open.live.last() as MessageEntry.Reply
        assertNull(reply.finalReply)
        assertEquals(emptyList(), reply.steps)
        assertEquals("q3", unanswered.settled.last().key)
    }

    @Test
    fun stepsBeforeTheFirstQuestionFormAReplyOfTheirOwn() {
        val orphan = stepOf("a0", null, textOf("Hello"))

        val conversation =
            ConversationBuilder().build(listOf(orphan, askOf("q1", "a0")), "q1", null)
        val empty = ConversationBuilder().build(emptyList(), null, null)

        assertEquals(listOf("a0", "q1"), conversation.settled.map { it.key })
        assertNull((conversation.settled[0] as MessageEntry.Reply).questionId)
        assertEquals(emptyList(), empty.settled + empty.live)
    }

    @Test
    fun closedTurnsKeepTheirEntriesWhileTheirMessagesStayTheSame() {
        val builder = ConversationBuilder()
        val first = builder.build(tree, "a3", null)

        val again = builder.build(tree.toList(), "a3", null)
        val relabeled =
            builder.build(
                tree.map { if (it.id == "a1") it.copy { label = "pin" } else it },
                "a3",
                null,
            )
        val renamed =
            builder.build(
                tree.map { if (it.id == "q2") it.copy { label = "pin" } else it },
                "a3",
                null,
            )

        assertSame(first.settled, again.settled)
        assertNotSame(first.settled[1], relabeled.settled[1])
        assertSame(first.settled[3], relabeled.settled[3])
        assertNotSame(first.settled[2], renamed.settled[2])
        assertEquals(first.settled.map { it.key }, renamed.settled.map { it.key })
    }

    @Test
    fun aStepIsFoundAmongAllReplies() {
        val entries = ConversationBuilder().build(tree, "a3", null).settled

        assertEquals("c1", entries.findStep("c1")?.id)
        assertNull(entries.findStep("missing"))
    }
}
