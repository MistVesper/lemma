package io.github.mistvesper.lemma.client

/**
 * One ordered block of a [ClientMessage]: plain [Text], model [Thinking], or a [ToolCall]. Instants
 * are epoch milliseconds, null where the service recorded none.
 */
sealed interface ClientContentBlock {

    data class Text(val text: String) : ClientContentBlock

    data class Thinking(
        val thinking: String,
        val startedAt: Long? = null,
        val finishedAt: Long? = null,
    ) : ClientContentBlock

    /** A tool call with [arguments] formatted as JSON text. */
    data class ToolCall(val id: String, val name: String, val arguments: String) :
        ClientContentBlock
}
