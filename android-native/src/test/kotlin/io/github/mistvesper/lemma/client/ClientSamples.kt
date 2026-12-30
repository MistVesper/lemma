package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.BlockDelta
import io.github.mistvesper.lemma.core.ContentBlock
import io.github.mistvesper.lemma.core.EndedRun
import io.github.mistvesper.lemma.core.EnvVar
import io.github.mistvesper.lemma.core.Environment
import io.github.mistvesper.lemma.core.Failure
import io.github.mistvesper.lemma.core.ListMessagesReply
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ModelCapabilities
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderEndpoint
import io.github.mistvesper.lemma.core.QueuedInput
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionControl
import io.github.mistvesper.lemma.core.SessionEvent
import io.github.mistvesper.lemma.core.SessionEventKind
import io.github.mistvesper.lemma.core.SessionEvents
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.core.SessionListFrame
import io.github.mistvesper.lemma.core.SessionReset
import io.github.mistvesper.lemma.core.ShellOption
import io.github.mistvesper.lemma.core.StepStart
import io.github.mistvesper.lemma.core.ToolCallOutput
import io.github.mistvesper.lemma.core.ToolCallStart
import io.github.mistvesper.lemma.core.ToolResult
import io.github.mistvesper.lemma.core.TurnOutcome
import io.github.mistvesper.lemma.core.TurnStart
import io.github.mistvesper.lemma.core.UpdateProviderEndpointRequest
import io.github.mistvesper.lemma.core.WebProvider
import io.github.mistvesper.lemma.core.WebProviderKind
import io.github.mistvesper.lemma.core.Workspace

/**
 * An enabled OpenAI Chat Completions [Model] named and identified by [id], with a context window,
 * usage in streams, and streaming on; tool calling is on unless [tools] is false.
 */
fun sampleModel(id: String, tools: Boolean = true): Model =
    Model(
        id = id,
        name = id,
        enabled = true,
        contextWindow = 1_000_000,
        vendor = "",
        releaseDate = "",
        capabilities =
            ModelCapabilities(
                tools = tools,
                imageInput = false,
                audioInput = false,
                videoInput = false,
                fileInput = false,
                developerRole = false,
                streamIncludeUsage = true,
                promptCacheKey = false,
                encryptedReasoning = false,
                deepseekWebSearch = false,
                glmWebSearch = false,
                googleSearch = false,
                urlContext = false,
                alwaysReplayReasoning = false,
                thinkingBlockBinding = false,
                inlineInstructions = false,
            ),
        params = listOf(ParamSpec("stream", ParamDomain.Bool(defaultValue = true))),
    )

/** The endpoint ID of [sampleProvider] `openai`. */
const val OPENAI_ENDPOINT = "openai:openai-chat-completions"

/** The ID of the endpoint through which [providerId] serves [apiFormat], as the engine forms it. */
fun sampleEndpointId(
    providerId: String,
    apiFormat: ApiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
): String {
    val format =
        when (apiFormat) {
            ApiFormat.OPEN_AI_RESPONSES -> "openai-responses"
            ApiFormat.OPEN_AI_CHAT_COMPLETIONS -> "openai-chat-completions"
            ApiFormat.ANTHROPIC_MESSAGES -> "anthropic-messages"
            ApiFormat.GOOGLE_GENERATIVE_AI -> "google-generative-ai"
        }
    return "$providerId:$format"
}

/** An endpoint of [providerId] offering [models]. */
fun sampleEndpoint(
    providerId: String,
    vararg models: String,
    apiFormat: ApiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
    enabled: Boolean = true,
    apiKey: String = "sk-test",
): ProviderEndpoint =
    ProviderEndpoint(
        id = sampleEndpointId(providerId, apiFormat),
        apiFormat = apiFormat,
        enabled = enabled,
        baseUrl = "https://api.example.com/v1",
        apiPath = "",
        apiKey = apiKey,
        models = models.map { sampleModel(it) },
    )

/**
 * A custom [Provider] named and identified by [id] whose OpenAI Chat Completions endpoint offers
 * [models].
 */
fun sampleProvider(
    id: String,
    vararg models: String,
    enabled: Boolean = true,
    apiKey: String = "sk-test",
    name: String = id,
): Provider =
    Provider(
        id = id,
        name = name,
        builtin = false,
        resettable = false,
        endpoints = listOf(sampleEndpoint(id, *models, enabled = enabled, apiKey = apiKey)),
    )

/** A built-in [Provider] whose endpoint for each of [formats] offers [models]. */
fun samplePredefinedProvider(
    id: String,
    vararg models: String,
    enabled: Boolean = false,
    apiKey: String = "",
    formats: List<ApiFormat> = listOf(ApiFormat.ANTHROPIC_MESSAGES),
): Provider =
    Provider(
        id = id,
        name = id,
        builtin = true,
        resettable = false,
        endpoints =
            formats.map {
                sampleEndpoint(id, *models, apiFormat = it, enabled = enabled, apiKey = apiKey)
                    .copy(baseUrl = "")
            },
    )

/** This provider with every endpoint adjusted by [change]. */
fun Provider.withEndpoints(change: ProviderEndpoint.() -> ProviderEndpoint): Provider =
    copy(endpoints = endpoints.map(change))

/** This provider with a copy of its first endpoint for each of [formats]. */
fun Provider.withFormats(vararg formats: ApiFormat): Provider =
    copy(
        endpoints =
            formats.map { endpoints.first().copy(id = sampleEndpointId(id, it), apiFormat = it) }
    )

/** This provider after the engine stored [request], which names one of its endpoints. */
fun Provider.applied(request: UpdateProviderEndpointRequest): Provider = withEndpoints {
    if (id != request.endpointId) {
        this
    } else {
        copy(
            baseUrl = request.baseUrl ?: baseUrl,
            apiKey = request.apiKey ?: apiKey,
            enabled = request.enabled ?: enabled,
            apiPath = request.apiPath ?: apiPath,
            models = request.models ?: models,
        )
    }
}

/** A [WebProvider] sample for tests, adjusted by [configure]. */
fun sampleWebProvider(
    id: String,
    kind: WebProviderKind,
    name: String,
    enabled: Boolean = false,
    configure: WebProvider.() -> WebProvider = { this },
): WebProvider =
    WebProvider(
            id = id,
            kind = kind,
            name = name,
            enabled = enabled,
            apiKey = "",
            searchRank = 0,
            fetchRank = 0,
        )
        .configure()

/** A settled [Message] whose default text block is its [id]. */
fun sampleMessage(
    id: String,
    role: MessageRole,
    endpointId: String? = null,
    model: String? = null,
    parentId: String? = null,
): Message =
    Message(
        id = id,
        parentId = parentId,
        role = role,
        blocks = if (id.isNotEmpty()) listOf(ContentBlock.Text(id)) else emptyList(),
        endpointId = endpointId,
        model = model,
        usage = null,
        status = MessageStatus.DONE,
        createdAt = 0L,
        failure = null,
        toolResult = null,
        label = null,
        contentFiltered = false,
    )

/** Replaces a [Message]'s blocks with a single text block for [text], or none when empty. */
fun Message.withText(text: String): Message =
    copy(blocks = if (text.isNotEmpty()) listOf(ContentBlock.Text(text)) else emptyList())

/** A tool-result [Message] linked to [callId], its result adjusted by [configure]. */
fun sampleToolMessage(
    id: String,
    parentId: String?,
    callId: String,
    content: String = "",
    configure: ToolResult.() -> ToolResult = { this },
): Message =
    Message(
        id = id,
        parentId = parentId,
        role = MessageRole.TOOL,
        blocks = if (content.isNotEmpty()) listOf(ContentBlock.Text(content)) else emptyList(),
        endpointId = null,
        model = null,
        usage = null,
        status = MessageStatus.DONE,
        createdAt = 0L,
        failure = null,
        toolResult =
            ToolResult(
                    toolCallId = callId,
                    toolName = "tool",
                    isError = false,
                    details = null,
                    startedAt = null,
                    finishedAt = null,
                )
                .configure(),
        label = null,
        contentFiltered = false,
    )

/** Wraps [messages] into the [ListMessagesReply] of a session this client controls. */
fun sampleMessageTree(
    messages: List<Message>,
    leafId: String? = messages.lastOrNull()?.id,
    activeMessageId: String? = null,
    control: SessionControl = SessionControl.YOURS,
    draft: String = "",
): ListMessagesReply =
    ListMessagesReply(
        messages = messages,
        leafId = leafId,
        activeMessageId = activeMessageId,
        control = control,
        draft = draft,
    )

/**
 * A [Session] this client controls in [directories], last updated at [updatedAt] epoch
 * milliseconds.
 */
fun sampleSession(
    id: String,
    title: String = id,
    updatedAt: Long = 0L,
    activeMessageId: String? = null,
    directories: List<String> = emptyList(),
): Session =
    Session(
        id = id,
        title = title,
        leafId = null,
        updatedAt = updatedAt,
        directories = directories,
        activeMessageId = activeMessageId,
        lastRun = null,
        control = SessionControl.YOURS,
        draft = "",
    )

/** The [Workspace] called [name] in the data directory of the app. */
/** The environment of a host with `bash` and `sh`, where [shell] is the chosen one, if any. */
fun sampleEnvironment(
    extraPath: List<String> = emptyList(),
    variables: List<EnvVar> = emptyList(),
    shell: String? = null,
): Environment =
    Environment(
        shell = shell,
        resolvedShell = shell ?: "bash",
        availableShells = listOf(ShellOption("bash", "Bash"), ShellOption("sh", "POSIX sh")),
        extraPath = extraPath,
        variables = variables,
    )

fun sampleWorkspace(name: String): Workspace =
    Workspace(name = name, path = "/data/user/0/lemma/files/workspaces/$name")

/** This session once its run ended with [outcome] at [endedAt]. */
fun Session.ended(outcome: TurnOutcome, endedAt: Long): Session =
    copy(activeMessageId = null, updatedAt = endedAt, lastRun = EndedRun(outcome, endedAt))

/** One frame of the session list with the changed [sessions] and the [deleted] ones. */
fun sampleSessionListFrame(
    vararg sessions: Session,
    reset: Boolean = false,
    deleted: List<String> = emptyList(),
): SessionListFrame =
    SessionListFrame(reset = reset, sessions = sessions.toList(), deleted = deleted)

/** Wraps [events] into one [SessionFrame] of [epoch]. */
fun sampleWatchFrame(vararg events: SessionEvent, epoch: Long = 1L): SessionFrame =
    SessionFrame.Events(SessionEvents(epoch = epoch, events = events.toList()))

/** The [SessionFrame] on which the client loads the messages again. */
fun sampleResetFrame(epoch: Long): SessionFrame = SessionFrame.Reset(SessionReset(epoch))

val SessionFrame.epoch: Long
    get() =
        when (this) {
            is SessionFrame.Events -> v1.epoch
            is SessionFrame.Reset -> v1.epoch
        }

/** The events of this frame, none for a reset. */
val SessionFrame.events: List<SessionEvent>
    get() =
        when (this) {
            is SessionFrame.Events -> v1.events
            is SessionFrame.Reset -> emptyList()
        }

/** Default minimal watch frame ending a turn immediately. */
fun defaultDoneFrame(): SessionFrame = sampleTurnFrame(sampleMessage("message-1", MessageRole.USER))

/**
 * One frame with the whole turn of [question]: the question and [answers] settle, then [end] closes
 * the turn.
 */
fun sampleTurnFrame(
    question: Message,
    vararg answers: Message,
    end: SessionEventKind = SessionEventKind.TurnDone,
): SessionFrame {
    val content = question.blocks.filterIsInstance<ContentBlock.Text>().joinToString("") { it.v1 }
    val started = sampleTurnStarted(1L, question.id, question.parentId, content)
    val settled =
        (listOf(question) + answers).mapIndexed { index, message ->
            sampleMessageSettled(index + 2L, message)
        }
    val ended = SessionEvent(seq = settled.size + 2L, occurredAt = 0L, kind = end)
    return sampleWatchFrame(started, *settled.toTypedArray(), ended)
}

/** Stamps [occurredAt] on a [SessionEvent] when [millis] is non-null. */
fun SessionEvent.at(millis: Long?): SessionEvent =
    if (millis == null) this else copy(occurredAt = millis)

fun sampleTurnStarted(
    seq: Long,
    messageId: String,
    parentId: String? = null,
    content: String = "",
    configure: TurnStart.() -> TurnStart = { this },
): SessionEvent =
    SessionEvent(
        seq = seq,
        occurredAt = 0L,
        kind =
            SessionEventKind.TurnStarted(
                TurnStart(
                        messageId = messageId,
                        parentId = parentId,
                        content = content,
                        endpointId = OPENAI_ENDPOINT,
                        model = "gpt-4o",
                    )
                    .configure()
            ),
    )

fun sampleStepStarted(
    seq: Long,
    messageId: String,
    parentId: String,
    endpointId: String = OPENAI_ENDPOINT,
    model: String = "gpt-4o",
): SessionEvent =
    SessionEvent(
        seq = seq,
        occurredAt = 0L,
        kind =
            SessionEventKind.StepStarted(
                StepStart(
                    messageId = messageId,
                    parentId = parentId,
                    endpointId = endpointId,
                    model = model,
                )
            ),
    )

fun sampleTextDelta(
    seq: Long,
    blockIndex: Int,
    content: String,
    at: Long? = null,
): SessionEvent =
    SessionEvent(
        seq = seq,
        occurredAt = at ?: 0L,
        kind = SessionEventKind.TextDelta(BlockDelta(blockIndex = blockIndex, content = content)),
    )

fun sampleThinkingDelta(
    seq: Long,
    blockIndex: Int,
    content: String,
    at: Long? = null,
): SessionEvent =
    SessionEvent(
        seq = seq,
        occurredAt = at ?: 0L,
        kind =
            SessionEventKind.ThinkingDelta(BlockDelta(blockIndex = blockIndex, content = content)),
    )

fun sampleToolCallStarted(
    seq: Long,
    blockIndex: Int,
    callId: String,
    name: String,
    arguments: String,
): SessionEvent =
    SessionEvent(
        seq = seq,
        occurredAt = 0L,
        kind =
            SessionEventKind.ToolCallStarted(
                ToolCallStart(
                    blockIndex = blockIndex,
                    callId = callId,
                    name = name,
                    arguments = arguments,
                )
            ),
    )

fun sampleToolCallUpdated(
    seq: Long,
    callId: String,
    delta: String,
    at: Long? = null,
): SessionEvent =
    SessionEvent(
        seq = seq,
        occurredAt = at ?: 0L,
        kind =
            SessionEventKind.ToolCallUpdated(ToolCallOutput(callId = callId, outputDelta = delta)),
    )

fun sampleMessageSettled(seq: Long, message: Message, at: Long? = null): SessionEvent =
    SessionEvent(
        seq = seq,
        occurredAt = at ?: 0L,
        kind = SessionEventKind.MessageSettled(message),
    )

fun sampleQueueUpdated(seq: Long, items: List<QueuedInput>, at: Long? = null): SessionEvent =
    SessionEvent(
        seq = seq,
        occurredAt = at ?: 0L,
        kind = SessionEventKind.QueueUpdated(items),
    )

fun sampleTurnDone(seq: Long, at: Long? = null): SessionEvent =
    SessionEvent(seq = seq, occurredAt = at ?: 0L, kind = SessionEventKind.TurnDone)

fun sampleTurnAborted(seq: Long, at: Long? = null): SessionEvent =
    SessionEvent(seq = seq, occurredAt = at ?: 0L, kind = SessionEventKind.TurnAborted)

fun sampleTurnError(seq: Long, failure: Failure, at: Long? = null): SessionEvent =
    SessionEvent(seq = seq, occurredAt = at ?: 0L, kind = SessionEventKind.TurnError(failure))
