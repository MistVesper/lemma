package io.github.mistvesper.lemma.client

import com.google.protobuf.Timestamp
import io.github.mistvesper.gen.lemma.v1.ApiFormat
import io.github.mistvesper.gen.lemma.v1.ListMessagesResponse
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.ModelTemplate
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.ProviderSource
import io.github.mistvesper.gen.lemma.v1.QueuedInput
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.ToolResultKt
import io.github.mistvesper.gen.lemma.v1.TurnOutcome
import io.github.mistvesper.gen.lemma.v1.TurnStartedKt
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.gen.lemma.v1.WebProvider
import io.github.mistvesper.gen.lemma.v1.WebProviderKt
import io.github.mistvesper.gen.lemma.v1.blockDelta
import io.github.mistvesper.gen.lemma.v1.boolDomain
import io.github.mistvesper.gen.lemma.v1.contentBlock
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.listMessagesResponse
import io.github.mistvesper.gen.lemma.v1.message
import io.github.mistvesper.gen.lemma.v1.messageSettled
import io.github.mistvesper.gen.lemma.v1.modelCapabilities
import io.github.mistvesper.gen.lemma.v1.modelTemplate
import io.github.mistvesper.gen.lemma.v1.paramSpec
import io.github.mistvesper.gen.lemma.v1.provider
import io.github.mistvesper.gen.lemma.v1.queueUpdated
import io.github.mistvesper.gen.lemma.v1.session
import io.github.mistvesper.gen.lemma.v1.sessionEvent
import io.github.mistvesper.gen.lemma.v1.stepStarted
import io.github.mistvesper.gen.lemma.v1.textBlock
import io.github.mistvesper.gen.lemma.v1.textDelta
import io.github.mistvesper.gen.lemma.v1.thinkingDelta
import io.github.mistvesper.gen.lemma.v1.toolCallStarted
import io.github.mistvesper.gen.lemma.v1.toolCallUpdated
import io.github.mistvesper.gen.lemma.v1.toolResult
import io.github.mistvesper.gen.lemma.v1.turnAborted
import io.github.mistvesper.gen.lemma.v1.turnDone
import io.github.mistvesper.gen.lemma.v1.turnError
import io.github.mistvesper.gen.lemma.v1.turnStarted
import io.github.mistvesper.gen.lemma.v1.watchSessionResponse
import io.github.mistvesper.gen.lemma.v1.webProvider

/** Converts Unix epoch milliseconds to a Protobuf [Timestamp]. */
fun epochTimestamp(millis: Long): Timestamp =
    Timestamp.newBuilder()
        .setSeconds(millis / 1_000L)
        .setNanos(((millis % 1_000L) * 1_000_000L).toInt())
        .build()

/**
 * The OpenAI [ModelTemplate] as the engine lists it: tool calling, usage in streams, and streaming
 * on.
 */
val SAMPLE_MODEL_TEMPLATE: ModelTemplate = modelTemplate {
    apiFormat = ApiFormat.API_FORMAT_OPENAI
    capabilities = modelCapabilities {
        tools = true
        streamIncludeUsage = true
    }
    params += paramSpec {
        key = "stream"
        flag = boolDomain { defaultValue = true }
    }
}

/** An OpenAI custom [Provider] named and identified by [id] offering [models]. */
fun sampleProvider(
    id: String,
    vararg models: String,
    enabled: Boolean = true,
    apiKey: String = "sk-test",
    name: String = id,
): Provider = provider {
    this.id = id
    source = ProviderSource.PROVIDER_SOURCE_CUSTOM
    identifier = id
    this.name = name
    this.enabled = enabled
    apiFormat = ApiFormat.API_FORMAT_OPENAI
    baseUrl = "https://api.example.com/v1"
    apiPath = ""
    this.apiKey = apiKey
    this.models.addAll(models.map { newModel(it, SAMPLE_MODEL_TEMPLATE) })
}

/** A predefined [Provider] serving Anthropic format with tool-capable [models]. */
fun samplePredefinedProvider(
    id: String,
    vararg models: String,
    enabled: Boolean = false,
    apiKey: String = "",
): Provider = provider {
    this.id = id
    source = ProviderSource.PROVIDER_SOURCE_PREDEFINED
    identifier = id
    name = id
    this.enabled = enabled
    apiFormat = ApiFormat.API_FORMAT_ANTHROPIC
    this.apiKey = apiKey
    this.models.addAll(models.map { newModel(it, SAMPLE_MODEL_TEMPLATE) })
}

/** A Protobuf [WebProvider] sample for tests. */
fun sampleWebProvider(
    id: String,
    kind: WebProvider.Kind,
    name: String,
    enabled: Boolean = false,
    configure: WebProviderKt.Dsl.() -> Unit = {},
): WebProvider = webProvider {
    this.id = id
    this.kind = kind
    this.name = name
    this.enabled = enabled
    configure()
}

/** A settled Protobuf [Message] whose default text block is its [id]. */
fun sampleMessage(
    id: String,
    role: MessageRole,
    providerId: String? = null,
    model: String? = null,
    parentId: String? = null,
): Message = message {
    this.id = id
    this.role = role
    status = MessageStatus.MESSAGE_STATUS_DONE
    if (id.isNotEmpty()) blocks += contentBlock { text = textBlock { text = id } }
    if (providerId != null) this.providerId = providerId
    if (model != null) this.model = model
    if (parentId != null) this.parentId = parentId
}

/** Replaces a [Message]'s blocks with a single text block for [text], or none when empty. */
fun Message.withText(text: String): Message = copy {
    blocks.clear()
    if (text.isNotEmpty()) blocks += contentBlock { this.text = textBlock { this.text = text } }
}

/** A Protobuf tool-result [Message] linked to [callId]. */
fun sampleToolMessage(
    id: String,
    parentId: String?,
    callId: String,
    content: String = "",
    configure: ToolResultKt.Dsl.() -> Unit = {},
): Message = message {
    this.id = id
    role = MessageRole.MESSAGE_ROLE_TOOL
    status = MessageStatus.MESSAGE_STATUS_DONE
    if (parentId != null) this.parentId = parentId
    if (content.isNotEmpty()) blocks += contentBlock { text = textBlock { text = content } }
    toolResult = toolResult {
        toolCallId = callId
        toolName = "tool"
        configure()
    }
}

/** Wraps [messages] into a Protobuf [ListMessagesResponse]. */
fun sampleMessageTree(
    messages: List<Message>,
    leafId: String? = messages.lastOrNull()?.id,
    activeMessageId: String? = null,
): ListMessagesResponse = listMessagesResponse {
    this.messages.addAll(messages)
    if (leafId != null) this.leafId = leafId
    if (activeMessageId != null) this.activeMessageId = activeMessageId
}

/** A Protobuf [Session] titled [title], last updated at [updatedAt] epoch milliseconds. */
fun sampleSession(
    id: String,
    title: String = id,
    updatedAt: Long = 0L,
    activeMessageId: String? = null,
): Session = session {
    this.id = id
    this.title = title
    if (updatedAt > 0L) this.updatedAt = epochTimestamp(updatedAt)
    if (activeMessageId != null) this.activeMessageId = activeMessageId
}

/**
 * Wraps [events] into one [WatchSessionResponse] frame with optional [epoch], [reset], and
 * [lastOutcome].
 */
fun sampleWatchFrame(
    vararg events: SessionEvent,
    epoch: Long = 1L,
    reset: Boolean = false,
    lastOutcome: TurnOutcome? = null,
): WatchSessionResponse = watchSessionResponse {
    this.epoch = epoch
    this.reset = reset
    this.events.addAll(events.toList())
    if (lastOutcome != null) this.lastOutcome = lastOutcome
}

/** Default minimal watch frame ending a turn immediately. */
fun defaultDoneFrame(): WatchSessionResponse =
    sampleWatchFrame(
        sampleTurnStarted(1L, "message-1"),
        sampleTurnDone(2L),
    )

/** Stamps [occurredAt] on a [SessionEvent] when [millis] is non-null. */
fun SessionEvent.at(millis: Long?): SessionEvent =
    if (millis == null) this else copy { occurredAt = epochTimestamp(millis) }

fun sampleTurnStarted(
    seq: Long,
    messageId: String,
    parentId: String? = null,
    content: String = "",
    configure: TurnStartedKt.Dsl.() -> Unit = {},
): SessionEvent = sessionEvent {
    this.seq = seq
    turnStarted = turnStarted {
        this.messageId = messageId
        if (parentId != null) this.parentId = parentId
        this.content = content
        providerId = "openai"
        model = "gpt-4o"
        configure()
    }
}

fun sampleStepStarted(
    seq: Long,
    messageId: String,
    parentId: String,
    providerId: String = "openai",
    model: String = "gpt-4o",
): SessionEvent = sessionEvent {
    this.seq = seq
    stepStarted = stepStarted {
        this.messageId = messageId
        this.parentId = parentId
        this.providerId = providerId
        this.model = model
    }
}

fun sampleTextDelta(
    seq: Long,
    blockIndex: Int,
    content: String,
    at: Long? = null,
): SessionEvent = sessionEvent {
    this.seq = seq
    if (at != null) occurredAt = epochTimestamp(at)
    blockDelta = blockDelta {
        this.blockIndex = blockIndex
        text = textDelta { this.content = content }
    }
}

fun sampleThinkingDelta(
    seq: Long,
    blockIndex: Int,
    content: String,
    at: Long? = null,
): SessionEvent = sessionEvent {
    this.seq = seq
    if (at != null) occurredAt = epochTimestamp(at)
    blockDelta = blockDelta {
        this.blockIndex = blockIndex
        thinking = thinkingDelta { this.content = content }
    }
}

fun sampleToolCallStarted(
    seq: Long,
    blockIndex: Int,
    callId: String,
    name: String,
    arguments: String,
): SessionEvent = sessionEvent {
    this.seq = seq
    toolCallStarted = toolCallStarted {
        this.blockIndex = blockIndex
        this.callId = callId
        this.name = name
        this.arguments = arguments
    }
}

fun sampleToolCallUpdated(
    seq: Long,
    callId: String,
    delta: String,
    at: Long? = null,
): SessionEvent = sessionEvent {
    this.seq = seq
    if (at != null) occurredAt = epochTimestamp(at)
    toolCallUpdated = toolCallUpdated {
        this.callId = callId
        outputDelta = delta
    }
}

fun sampleMessageSettled(seq: Long, message: Message, at: Long? = null): SessionEvent =
    sessionEvent {
        this.seq = seq
        if (at != null) occurredAt = epochTimestamp(at)
        messageSettled = messageSettled { this.message = message }
    }

fun sampleQueueUpdated(seq: Long, items: List<QueuedInput>, at: Long? = null): SessionEvent =
    sessionEvent {
        this.seq = seq
        if (at != null) occurredAt = epochTimestamp(at)
        queueUpdated = queueUpdated { this.items.addAll(items) }
    }

fun sampleTurnDone(seq: Long, at: Long? = null): SessionEvent = sessionEvent {
    this.seq = seq
    if (at != null) occurredAt = epochTimestamp(at)
    turnDone = turnDone {}
}

fun sampleTurnAborted(seq: Long, at: Long? = null): SessionEvent = sessionEvent {
    this.seq = seq
    if (at != null) occurredAt = epochTimestamp(at)
    turnAborted = turnAborted {}
}

fun sampleTurnError(seq: Long, message: String, at: Long? = null): SessionEvent = sessionEvent {
    this.seq = seq
    if (at != null) occurredAt = epochTimestamp(at)
    turnError = turnError { this.message = message }
}
