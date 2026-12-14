package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.MessageRole as ProtoRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus as ProtoStatus
import io.github.mistvesper.gen.lemma.v1.contentBlock
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.message
import io.github.mistvesper.gen.lemma.v1.textBlock
import io.github.mistvesper.gen.lemma.v1.thinkingBlock
import io.github.mistvesper.gen.lemma.v1.toolCallBlock
import io.github.mistvesper.gen.lemma.v1.toolResult
import io.github.mistvesper.gen.lemma.v1.webSearchBlock
import io.github.mistvesper.lemma.client.epochTimestamp
import io.github.mistvesper.lemma.i18n.UiText
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class UiMessageTest {

    @Test
    fun protoMessagesConvertRolesStatusesBlocksAndOptionalFieldsDirectly() {
        val failed = message {
            id = "a1"
            role = ProtoRole.MESSAGE_ROLE_ASSISTANT
            status = ProtoStatus.MESSAGE_STATUS_ERROR
            error = "boom"
            parentId = "u1"
            label = "pinned"
            createdAt = epochTimestamp(1_000L)
            blocks += contentBlock { text = textBlock { text = "First" } }
            blocks += contentBlock {
                thinking = thinkingBlock {
                    thinking = "plan"
                    startedAt = epochTimestamp(10L)
                    finishedAt = epochTimestamp(20L)
                }
            }
            blocks += contentBlock { thinking = thinkingBlock { thinking = "bare" } }
            blocks += contentBlock { text = textBlock { text = "" } }
            blocks += contentBlock { text = textBlock { text = "Second" } }
            blocks += contentBlock { webSearch = webSearchBlock { query = "q" } }
            blocks += contentBlock {}
        }

        val ui = failed.toUiMessage()
        assertEquals(UiText.Raw("boom"), ui.error)
        assertEquals("First\n\nSecond", ui.content)
        assertEquals(UiMessageStatus.Error, ui.status)
        assertEquals("u1", ui.parentId)
        assertEquals("pinned", ui.label)
        assertEquals(1_000L, ui.createdAt)
        assertNull(failed.copy { error = "" }.toUiMessage().error)

        val user = message {
            id = "u1"
            role = ProtoRole.MESSAGE_ROLE_USER
            status = ProtoStatus.MESSAGE_STATUS_ABORTED
            parentId = ""
            label = "   "
        }
            .toUiMessage()
        assertEquals(MessageRole.User, user.role)
        assertEquals(UiMessageStatus.Aborted, user.status)
        assertNull(user.parentId)
        assertNull(user.label)

        val unspecified = message {
            id = "u0"
            role = ProtoRole.MESSAGE_ROLE_UNSPECIFIED
            status = ProtoStatus.MESSAGE_STATUS_UNSPECIFIED
        }
            .toUiMessage()
        assertEquals(MessageRole.Assistant, unspecified.role)
        assertEquals(UiMessageStatus.Done, unspecified.status)
    }

    @Test
    fun toolResultsFoldOutputDetailsAndInstantsIntoMatchingToolCalls() {
        val messages = sampleToolFoldMessages()
        val withoutResults = messages.take(2).map { it.toUiMessage() }.withToolResults()
        assertEquals(listOf("q1", "a0"), withoutResults.map { it.id })

        val folded = messages.map { it.toUiMessage() }.withToolResults()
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
        assertNull(folded[4].toolResult?.startedAt)
        assertNull(folded[4].toolResult?.finishedAt)
    }

    private fun sampleToolFoldMessages() =
        listOf(
            message {
                id = "q1"
                role = ProtoRole.MESSAGE_ROLE_USER
                blocks += contentBlock { text = textBlock { text = "Hi" } }
            },
            message {
                id = "a0"
                role = ProtoRole.MESSAGE_ROLE_ASSISTANT
                blocks += contentBlock { text = textBlock { text = "Hello" } }
            },
            message {
                id = "a1"
                role = ProtoRole.MESSAGE_ROLE_ASSISTANT
                blocks += contentBlock {
                    thinking = thinkingBlock {
                        thinking = "plan"
                        startedAt = epochTimestamp(100L)
                        finishedAt = epochTimestamp(200L)
                    }
                }
                blocks += contentBlock {
                    toolCall = toolCallBlock {
                        id = "c1"
                        name = "bash"
                        arguments = "{}"
                    }
                }
                blocks += contentBlock {
                    toolCall = toolCallBlock {
                        id = "c2"
                        name = "read_file"
                        arguments = "{}"
                    }
                }
            },
            message {
                id = "t1"
                role = ProtoRole.MESSAGE_ROLE_TOOL
                blocks += contentBlock { text = textBlock { text = "denied" } }
                toolResult = toolResult {
                    toolCallId = "c1"
                    toolName = "bash"
                    isError = true
                    details = """{"exit_code":1}"""
                    startedAt = epochTimestamp(300L)
                    finishedAt = epochTimestamp(450L)
                }
            },
            message {
                id = "t2"
                role = ProtoRole.MESSAGE_ROLE_TOOL
                toolResult = toolResult {
                    toolCallId = "c-other"
                    toolName = "bash"
                }
            },
        )
}
