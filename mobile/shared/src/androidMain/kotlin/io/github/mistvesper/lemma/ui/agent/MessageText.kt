package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.lemma.client.epochMillis

/** The non-empty text blocks of this message joined by blank lines. */
internal val Message.content: String
    get() =
        blocksList
            .mapNotNull { block -> block.text.text.takeIf { block.hasText() && it.isNotEmpty() } }
            .joinToString("\n\n")

/**
 * True once the engine settled this message; the partial messages of a live run carry
 * `MESSAGE_STATUS_UNSPECIFIED`.
 */
internal val Message.isSettled: Boolean
    get() = status != MessageStatus.MESSAGE_STATUS_UNSPECIFIED

/** The parent of this message, or null for a root. */
internal val Message.parentIdOrNull: String?
    get() = parentId.takeIf { hasParentId() && it.isNotEmpty() }

/** The bookmark label of this message, or null when it has none. */
internal val Message.labelOrNull: String?
    get() = label.takeIf { hasLabel() && it.isNotBlank() }

/** When this message was created, in epoch milliseconds, or null when unknown. */
internal val Message.createdAtMillis: Long?
    get() = if (hasCreatedAt()) createdAt.epochMillis() else null
