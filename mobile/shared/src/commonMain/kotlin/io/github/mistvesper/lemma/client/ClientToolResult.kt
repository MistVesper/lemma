package io.github.mistvesper.lemma.client

/**
 * Execution metadata of a tool message answering [toolCallId] of [toolName]: whether it failed,
 * structured UI [details] as JSON text (empty when absent), and its epoch-millisecond instants.
 */
data class ClientToolResult(
    val toolCallId: String,
    val toolName: String,
    val isError: Boolean,
    val details: String = "",
    val startedAt: Long? = null,
    val finishedAt: Long? = null,
)
