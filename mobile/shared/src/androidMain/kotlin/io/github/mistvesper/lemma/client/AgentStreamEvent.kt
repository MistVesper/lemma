package io.github.mistvesper.lemma.client

/**
 * One streamed event of a session run, ordered by its 1-based [seq]. [occurredAt] is the service
 * instant in epoch milliseconds, null when the service sent none.
 */
sealed interface AgentStreamEvent {
    val seq: Long
    val occurredAt: Long?

    /** A user turn committed [messageId] under [parentId] and began running with [model]. */
    data class TurnStarted(
        override val seq: Long,
        val messageId: String,
        val parentId: String?,
        val content: String,
        val providerId: String,
        val model: String,
        override val occurredAt: Long? = null,
    ) : AgentStreamEvent

    /** A model step began writing the assistant message [messageId] under [parentId]. */
    data class StepStarted(
        override val seq: Long,
        val messageId: String,
        val parentId: String,
        val providerId: String,
        val model: String,
        override val occurredAt: Long? = null,
    ) : AgentStreamEvent

    data class TextDelta(
        override val seq: Long,
        val blockIndex: Int,
        val content: String,
        override val occurredAt: Long? = null,
    ) : AgentStreamEvent

    data class ThinkingDelta(
        override val seq: Long,
        val blockIndex: Int,
        val content: String,
        override val occurredAt: Long? = null,
    ) : AgentStreamEvent

    /** The current step started executing tool [name] at [blockIndex] with JSON [arguments]. */
    data class ToolCallStarted(
        override val seq: Long,
        val blockIndex: Int,
        val callId: String,
        val name: String,
        val arguments: String,
        override val occurredAt: Long? = null,
    ) : AgentStreamEvent

    /** Running tool call [callId] emitted incremental output [outputDelta]. */
    data class ToolCallUpdated(
        override val seq: Long,
        val callId: String,
        val outputDelta: String,
        override val occurredAt: Long? = null,
    ) : AgentStreamEvent

    /**
     * Tool call [callId] settled with model-facing [content] and structured UI [details] JSON;
     * [isError] marks a failed call.
     */
    data class ToolCallFinished(
        override val seq: Long,
        val callId: String,
        val content: String,
        val isError: Boolean,
        val details: String = "",
        override val occurredAt: Long? = null,
    ) : AgentStreamEvent

    /** The session's pending steer and follow-up queue changed to [items]. */
    data class QueueUpdated(
        override val seq: Long,
        val items: List<ClientQueuedInput>,
        override val occurredAt: Long? = null,
    ) : AgentStreamEvent

    /** The current turn completed and its messages are stored. */
    data class TurnDone(override val seq: Long, override val occurredAt: Long? = null) :
        AgentStreamEvent

    /** The active run was stopped by an abort. */
    data class TurnAborted(override val seq: Long, override val occurredAt: Long? = null) :
        AgentStreamEvent

    /** The active run failed with [message]. */
    data class TurnError(
        override val seq: Long,
        val message: String,
        override val occurredAt: Long? = null,
    ) : AgentStreamEvent

    /** An event kind this client does not know; its [seq] still advances the watch cursor. */
    data class Unknown(override val seq: Long, override val occurredAt: Long? = null) :
        AgentStreamEvent
}
