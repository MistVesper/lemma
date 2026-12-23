package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.ContentBlock
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.WebSearchBlock
import kotlin.test.Test
import kotlin.test.assertEquals

class MessageTextTest {

    @Test
    fun theContentJoinsTheNonEmptyTextBlocks() {
        val reply =
            stepOf(
                "a1",
                "q1",
                textOf("First"),
                thinkingOf("plan"),
                textOf(""),
                textOf("Second"),
                ContentBlock.WebSearch(
                    WebSearchBlock(id = "w1", query = "q", sources = emptyList())
                ),
            )

        assertEquals("First\n\nSecond", reply.content)
    }

    @Test
    fun absentEmptyOrBlankFieldsReadAsNull() {
        val bare =
            Message(
                id = "m1",
                parentId = null,
                role = MessageRole.USER,
                blocks = emptyList(),
                providerId = null,
                model = null,
                status = MessageStatus.DONE,
                createdAt = 0L,
                failure = null,
                toolResult = null,
                label = null,
                contentFiltered = false,
            )
        val blank = bare.copy(parentId = "", label = "  ")
        val full =
            bare.copy(
                parentId = "p1",
                label = "pinned",
                createdAt = 1_500L,
                status = MessageStatus.ABORTED,
            )

        assertEquals(
            listOf(null, null, null, null, null, "p1", "pinned", 1_500L),
            listOf(
                bare.parentIdOrNull,
                bare.labelOrNull,
                bare.createdAtMillis,
                blank.parentIdOrNull,
                blank.labelOrNull,
                full.parentIdOrNull,
                full.labelOrNull,
                full.createdAtMillis,
            ),
        )
    }
}
