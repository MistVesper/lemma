package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Immutable
import io.github.mistvesper.lemma.core.Usage
import io.github.mistvesper.lemma.surface.ReplyView
import io.github.mistvesper.lemma.surface.StepSummary
import io.github.mistvesper.lemma.surface.StepView
import io.github.mistvesper.lemma.surface.TurnState
import io.github.mistvesper.lemma.surface.TurnView
import io.github.mistvesper.lemma.ui.components.MarkdownChunk
import io.github.mistvesper.lemma.ui.components.splitMarkdownChunks

/**
 * One row of the virtualized message list: a question, or one part of its reply, so a long reply
 * composes only the markdown chunks on screen. [startsEntry] marks a question and the first row of
 * a reply.
 */
@Immutable
internal sealed interface MessageRow {
    val key: String
    val startsEntry: Boolean

    /** The question [text] of the turn [turnKey]. */
    @Immutable
    data class Question(val turnKey: String, val text: String) : MessageRow {
        override val key
            get() = turnKey

        override val startsEntry
            get() = true
    }

    /** The timeline of [steps], and the thinking hint while the turn is [pending]. */
    @Immutable
    data class Steps(
        val turnKey: String,
        val steps: List<StepView>,
        val summary: StepSummary,
        val pending: Boolean,
        override val startsEntry: Boolean,
    ) : MessageRow {
        override val key
            get() = "$turnKey:steps"
    }

    /** The markdown [chunk] of the reply [messageId]. */
    @Immutable
    data class Text(
        val messageId: String,
        val chunk: MarkdownChunk,
        override val startsEntry: Boolean,
    ) : MessageRow {
        override val key
            get() = "$messageId:${chunk.index}"
    }

    /**
     * How a closed turn ended, told by its [state]: a failure line, or the actions on its [reply]
     * and on the question [questionId], below a stop notice when the user stopped it and beside the
     * turn's [usage] once it is done.
     */
    @Immutable
    data class Outcome(
        val turnKey: String,
        val questionId: String?,
        val state: TurnState,
        val reply: ReplyView?,
        val usage: Usage?,
        override val startsEntry: Boolean,
    ) : MessageRow {
        override val key
            get() = "$turnKey:outcome"
    }
}

/** The rows of [turn]: its question, its steps, the chunks of its reply, then how it ended. */
internal fun messageRows(turn: TurnView): List<MessageRow> = buildList {
    add(MessageRow.Question(turn.key, turn.question))
    if (turn.steps.isNotEmpty() || turn.pending) {
        add(MessageRow.Steps(turn.key, turn.steps, turn.summary, turn.pending, startsEntry = true))
    }
    turn.reply?.let { reply ->
        for (chunk in splitMarkdownChunks(reply.text)) {
            add(MessageRow.Text(reply.messageId, chunk, startsEntry = size == 1))
        }
    }
    when (turn.state) {
        TurnState.Done,
        TurnState.Aborted,
        is TurnState.Failed ->
            add(
                MessageRow.Outcome(
                    turnKey = turn.key,
                    questionId = turn.questionId,
                    state = turn.state,
                    reply = turn.reply,
                    usage = turn.usage,
                    startsEntry = size == 1,
                )
            )
        TurnState.Open,
        TurnState.Unanswered -> Unit
    }
}
