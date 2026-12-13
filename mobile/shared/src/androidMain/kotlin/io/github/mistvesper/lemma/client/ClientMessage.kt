package io.github.mistvesper.lemma.client

/**
 * A stored session message. [role] is `user`, `assistant`, or `tool`; [blocks] holds its ordered
 * content blocks, and a tool message carries execution metadata in [toolResult]. Instants are epoch
 * milliseconds, null where the service recorded none. [label] is the user's bookmark on this tree
 * node.
 */
data class ClientMessage(
    val id: String,
    val role: String,
    val blocks: List<ClientContentBlock> = emptyList(),
    val status: MessageStatus = MessageStatus.Done,
    val error: String = "",
    val providerId: String? = null,
    val model: String? = null,
    val toolResult: ClientToolResult? = null,
    val parentId: String? = null,
    val label: String? = null,
    val createdAt: Long? = null,
)
