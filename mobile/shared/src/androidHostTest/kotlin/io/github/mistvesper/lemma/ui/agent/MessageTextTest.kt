package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.contentBlock
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.message
import io.github.mistvesper.gen.lemma.v1.webSearchBlock
import io.github.mistvesper.lemma.client.epochTimestamp
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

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
                contentBlock { webSearch = webSearchBlock { query = "q" } },
                contentBlock {},
            )

        assertEquals("First\n\nSecond", reply.content)
    }

    @Test
    fun absentEmptyOrBlankFieldsReadAsNull() {
        val bare = message { id = "m1" }
        val blank = bare.copy {
            parentId = ""
            label = "  "
        }
        val full = bare.copy {
            parentId = "p1"
            label = "pinned"
            createdAt = epochTimestamp(1_500)
            status = MessageStatus.MESSAGE_STATUS_ABORTED
        }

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
        assertFalse(bare.isSettled)
        assertTrue(full.isSettled)
    }
}
