package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Immutable

/** One immutable entry of the message list: a question, or the reply that answers it. */
@Immutable
internal sealed interface MessageEntry {
    val key: String

    /** A user [message]. */
    @Immutable
    data class Question(val message: UiMessage) : MessageEntry {
        override val key
            get() = message.id
    }

    /**
     * The assistant [messages] that answer the question [questionId], oldest first, with the
     * [steps] they took; the last message holds the reply's text and how it ended.
     */
    @Immutable
    data class Reply(val questionId: String?, val messages: List<UiMessage>) : MessageEntry {
        val steps = buildTurnSteps(messages)

        override val key
            get() = if (questionId == null) messages.first().id else "$questionId:reply"
    }
}

/** These user and assistant messages as list entries: each question, then one reply for it. */
internal fun List<UiMessage>.toEntries(): List<MessageEntry> = buildList {
    var questionId: String? = null
    val replyMessages = mutableListOf<UiMessage>()
    fun closeReply() {
        if (replyMessages.isNotEmpty()) add(MessageEntry.Reply(questionId, replyMessages.toList()))
        replyMessages.clear()
    }
    for (message in this@toEntries) {
        if (message.role == MessageRole.User) {
            closeReply()
            add(MessageEntry.Question(message))
            questionId = message.id
        } else {
            replyMessages += message
        }
    }
    closeReply()
}

/** The step [id] among [entries], or null when none has it. */
internal fun List<MessageEntry>.findStep(id: String): TurnStep? =
    filterIsInstance<MessageEntry.Reply>().firstNotNullOfOrNull { reply ->
        reply.steps.find { it.id == id }
    }
