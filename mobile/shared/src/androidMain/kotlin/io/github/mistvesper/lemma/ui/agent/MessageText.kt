package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.ContentBlock
import io.github.mistvesper.lemma.core.Message

/** The non-empty text blocks of this message joined by blank lines. */
internal val Message.content: String
    get() =
        blocks
            .filterIsInstance<ContentBlock.Text>()
            .map { it.v1 }
            .filter { it.isNotEmpty() }
            .joinToString("\n\n")

/** The parent of this message, or null for a root. */
internal val Message.parentIdOrNull: String?
    get() = parentId?.takeIf { it.isNotEmpty() }

/** The bookmark label of this message, or null when it has none. */
internal val Message.labelOrNull: String?
    get() = label?.takeIf { it.isNotBlank() }

/** When this message was created, in epoch milliseconds, or null when unknown. */
internal val Message.createdAtMillis: Long?
    get() = createdAt.takeIf { it > 0L }
