package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.ContentBlock
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.contentBlock
import io.github.mistvesper.gen.lemma.v1.message
import io.github.mistvesper.gen.lemma.v1.textBlock
import io.github.mistvesper.gen.lemma.v1.thinkingBlock
import io.github.mistvesper.gen.lemma.v1.toolCallBlock
import io.github.mistvesper.gen.lemma.v1.toolResult
import io.github.mistvesper.lemma.client.epochTimestamp

/** A text block of [text]. */
fun textOf(text: String): ContentBlock = contentBlock { this.text = textBlock { this.text = text } }

/** A thinking block of [text] between [startedAt] and [finishedAt], in epoch milliseconds. */
fun thinkingOf(text: String, startedAt: Long? = null, finishedAt: Long? = null): ContentBlock =
    contentBlock {
        thinking = thinkingBlock {
            thinking = text
            if (startedAt != null) this.startedAt = epochTimestamp(startedAt)
            if (finishedAt != null) this.finishedAt = epochTimestamp(finishedAt)
        }
    }

/** A call [id] of tool [name] with [arguments]. */
fun callOf(id: String, name: String = "bash", arguments: String = "{}"): ContentBlock =
    contentBlock {
        toolCall = toolCallBlock {
            this.id = id
            this.name = name
            this.arguments = arguments
        }
    }

/** A user message [id] under [parentId] asking [text]. */
fun askOf(id: String, parentId: String? = null, text: String = id): Message = message {
    this.id = id
    if (parentId != null) this.parentId = parentId
    role = MessageRole.MESSAGE_ROLE_USER
    status = MessageStatus.MESSAGE_STATUS_DONE
    blocks += textOf(text)
}

/** An assistant step [id] under [parentId] with [blocks]; [status] unspecified streams it. */
fun stepOf(
    id: String,
    parentId: String?,
    vararg blocks: ContentBlock,
    status: MessageStatus = MessageStatus.MESSAGE_STATUS_DONE,
): Message = message {
    this.id = id
    if (parentId != null) this.parentId = parentId
    role = MessageRole.MESSAGE_ROLE_ASSISTANT
    this.status = status
    providerId = "openai"
    model = "gpt-4o"
    this.blocks += blocks.toList()
}

/** The settled result [id] of call [callId] under [parentId] with [output]. */
fun resultOf(
    id: String,
    parentId: String?,
    callId: String,
    output: String = "out",
    isError: Boolean = false,
): Message = message {
    this.id = id
    if (parentId != null) this.parentId = parentId
    role = MessageRole.MESSAGE_ROLE_TOOL
    status = MessageStatus.MESSAGE_STATUS_DONE
    blocks += textOf(output)
    toolResult = toolResult {
        toolCallId = callId
        toolName = "bash"
        this.isError = isError
    }
}
