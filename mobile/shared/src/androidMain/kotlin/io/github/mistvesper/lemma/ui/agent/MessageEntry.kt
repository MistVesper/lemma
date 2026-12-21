package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Immutable
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus

/** One immutable entry of the message list: a question, or the reply that answers it. */
@Immutable
internal sealed interface MessageEntry {
    val key: String

    /** The list rows that show this entry, top to bottom. */
    val rows: List<MessageRow>

    /** A user [message]. */
    @Immutable
    data class Question(val message: Message) : MessageEntry {
        override val key: String
            get() = message.id

        override val rows
            get() = listOf(MessageRow.Question(message))
    }

    /**
     * The assistant steps and tool results ([items]) that answer the question [questionId], oldest
     * first, with the [steps] they took; [finalReply], the last assistant step, holds the reply's
     * text and how it ended. An [open] reply belongs to the turn that still runs.
     */
    @Immutable
    data class Reply(val questionId: String?, val items: List<Message>, val open: Boolean) :
        MessageEntry {
        val steps = buildTurnSteps(items, open)

        val finalReply: Message? = items.lastOrNull {
            it.role == MessageRole.MESSAGE_ROLE_ASSISTANT
        }

        /** Whether the reply runs without any block of its final step to show yet. */
        val pending: Boolean
            get() = open && finalReply?.blocksList.isNullOrEmpty()

        /** How the closed reply ended, or null while it runs or holds no step. */
        val outcome: MessageStatus?
            get() = if (open) null else finalReply?.status

        /** Why the closed reply failed; the unset failure while it did not. */
        val failure: Failure
            get() = finalReply?.failure ?: Failure.getDefaultInstance()

        /** Whether the provider's content policy ended this reply early. */
        val contentFiltered: Boolean
            get() = finalReply?.contentFiltered == true

        override val key: String
            get() = if (questionId == null) items.first().id else "$questionId:reply"

        override val rows: List<MessageRow> = replyRows(this)
    }
}

/** The step [id] among [entries], or null when none has it. */
internal fun List<MessageEntry>.findStep(id: String): TurnStep? =
    filterIsInstance<MessageEntry.Reply>().firstNotNullOfOrNull { reply ->
        reply.steps.find { it.id == id }
    }
