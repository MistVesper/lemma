package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.ClientContentBlock
import io.github.mistvesper.lemma.client.ClientMessage
import io.github.mistvesper.lemma.client.ClientToolResult
import io.github.mistvesper.lemma.client.MessageStatus
import io.github.mistvesper.lemma.i18n.UiText
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class UiMessageTest {

    @Test
    fun aFailedMessageShowsItsErrorAsReceivedAndConcatenatesNonEmptyTextBlocks() {
        val failed =
            ClientMessage(
                "a1",
                "assistant",
                blocks =
                    listOf(
                        ClientContentBlock.Text("First"),
                        ClientContentBlock.Thinking("plan", 10, 20),
                        ClientContentBlock.Text(""),
                        ClientContentBlock.Text("Second"),
                    ),
                status = MessageStatus.Error,
                error = "boom",
            )

        val ui = failed.toUiMessage()
        assertEquals(UiText.Raw("boom"), ui.error)
        assertEquals("First\n\nSecond", ui.content)
        assertNull(failed.copy(error = "").toUiMessage().error)
        assertEquals(MessageRole.User, ClientMessage("u1", "user").toUiMessage().role)
    }

    @Test
    fun toolResultsFoldOutputDetailsAndInstantsIntoMatchingToolCalls() {
        val user = ClientMessage("q1", "user", listOf(ClientContentBlock.Text("Hi")))
        val plainReply = ClientMessage("a0", "assistant", listOf(ClientContentBlock.Text("Hello")))
        val reply =
            ClientMessage(
                "a1",
                "assistant",
                blocks =
                    listOf(
                        ClientContentBlock.Thinking("plan", 100, 200),
                        ClientContentBlock.ToolCall("c1", "bash", "{}"),
                        ClientContentBlock.ToolCall("c2", "read_file", "{}"),
                    ),
            )
        val result =
            ClientMessage(
                "t1",
                "tool",
                blocks = listOf(ClientContentBlock.Text("denied")),
                toolResult =
                    ClientToolResult(
                        toolCallId = "c1",
                        toolName = "bash",
                        isError = true,
                        details = """{"exit_code":1}""",
                        startedAt = 300,
                        finishedAt = 450,
                    ),
            )

        val withoutResults = listOf(user.toUiMessage(), plainReply.toUiMessage()).withToolResults()
        assertEquals(listOf("q1", "a0"), withoutResults.map { it.id })

        val folded =
            listOf(user, plainReply, reply, result).map { it.toUiMessage() }.withToolResults()
        assertEquals(
            listOf(
                UiBlock.Thinking("plan", 100, 200),
                UiToolCall(
                    id = "c1",
                    name = "bash",
                    arguments = "{}",
                    running = false,
                    output = "denied",
                    details = """{"exit_code":1}""",
                    isError = true,
                    startedAt = 300,
                    finishedAt = 450,
                ),
                UiToolCall("c2", "read_file", "{}", running = false),
            ),
            folded[2].blocks,
        )
    }
}
