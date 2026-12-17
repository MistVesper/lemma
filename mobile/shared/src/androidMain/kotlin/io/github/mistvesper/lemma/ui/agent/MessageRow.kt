package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Immutable
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.lemma.ui.components.MarkdownChunk
import io.github.mistvesper.lemma.ui.components.splitMarkdownChunks

/**
 * One row of the virtualized message list: a question, or one part of a reply, so a long reply
 * composes only the markdown chunks on screen. [startsEntry] marks the first row of its entry.
 */
@Immutable
internal sealed interface MessageRow {
    val key: String
    val startsEntry: Boolean

    /** A user [message]. */
    @Immutable
    data class Question(val message: Message) : MessageRow {
        override val key: String
            get() = message.id

        override val startsEntry
            get() = true
    }

    /** The step timeline of [reply], and the thinking hint while its final step shows nothing. */
    @Immutable
    data class Steps(val reply: MessageEntry.Reply, override val startsEntry: Boolean) :
        MessageRow {
        override val key
            get() = "${reply.key}:steps"
    }

    /** The markdown [chunk] of the text of the reply step [messageId]. */
    @Immutable
    data class Text(
        val messageId: String,
        val chunk: MarkdownChunk,
        override val startsEntry: Boolean,
    ) : MessageRow {
        override val key
            get() = "$messageId:${chunk.index}"
    }

    /** How [reply] ended: its stop notice, or its actions once it is done. */
    @Immutable
    data class Outcome(val reply: MessageEntry.Reply, override val startsEntry: Boolean) :
        MessageRow {
        override val key
            get() = "${reply.key}:outcome"
    }
}

/** The rows of [reply]: its steps, the chunks of its final step's text, then how it ended. */
internal fun replyRows(reply: MessageEntry.Reply): List<MessageRow> {
    val rows = mutableListOf<MessageRow>()
    if (reply.steps.isNotEmpty() || reply.pending) rows += MessageRow.Steps(reply, rows.isEmpty())
    reply.finalReply?.let { step ->
        for (chunk in splitMarkdownChunks(step.content)) {
            rows += MessageRow.Text(step.id, chunk, rows.isEmpty())
        }
    }
    val outcome = reply.outcome
    if (
        outcome == MessageStatus.MESSAGE_STATUS_ABORTED ||
            outcome == MessageStatus.MESSAGE_STATUS_DONE
    ) {
        rows += MessageRow.Outcome(reply, rows.isEmpty())
    }
    return rows
}
