package io.github.mistvesper.lemma.network

import com.google.protobuf.Timestamp
import io.github.mistvesper.gen.lemma.v1.ApiFormat as ProtoApiFormat
import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.InputDisposition
import io.github.mistvesper.gen.lemma.v1.MessageStatus as ProtoMessageStatus
import io.github.mistvesper.gen.lemma.v1.Model
import io.github.mistvesper.gen.lemma.v1.ProviderSource
import io.github.mistvesper.gen.lemma.v1.WebProvider
import io.github.mistvesper.gen.lemma.v1.anthropicFeatures
import io.github.mistvesper.gen.lemma.v1.blockDelta
import io.github.mistvesper.gen.lemma.v1.contentBlock
import io.github.mistvesper.gen.lemma.v1.geminiFeatures
import io.github.mistvesper.gen.lemma.v1.message
import io.github.mistvesper.gen.lemma.v1.model
import io.github.mistvesper.gen.lemma.v1.openaiChatFeatures
import io.github.mistvesper.gen.lemma.v1.openaiResponsesFeatures
import io.github.mistvesper.gen.lemma.v1.provider
import io.github.mistvesper.gen.lemma.v1.queueUpdated
import io.github.mistvesper.gen.lemma.v1.queuedInput
import io.github.mistvesper.gen.lemma.v1.sendInputResponse
import io.github.mistvesper.gen.lemma.v1.sessionEvent
import io.github.mistvesper.gen.lemma.v1.stepStarted
import io.github.mistvesper.gen.lemma.v1.textBlock
import io.github.mistvesper.gen.lemma.v1.textDelta
import io.github.mistvesper.gen.lemma.v1.thinkingBlock
import io.github.mistvesper.gen.lemma.v1.thinkingDelta
import io.github.mistvesper.gen.lemma.v1.toolCallBlock
import io.github.mistvesper.gen.lemma.v1.toolCallFinished
import io.github.mistvesper.gen.lemma.v1.toolCallStarted
import io.github.mistvesper.gen.lemma.v1.toolCallUpdated
import io.github.mistvesper.gen.lemma.v1.toolResult
import io.github.mistvesper.gen.lemma.v1.turnAborted
import io.github.mistvesper.gen.lemma.v1.turnDone
import io.github.mistvesper.gen.lemma.v1.turnError
import io.github.mistvesper.gen.lemma.v1.turnStarted
import io.github.mistvesper.gen.lemma.v1.webProvider
import io.github.mistvesper.gen.lemma.v1.webSearchBlock
import io.github.mistvesper.gen.lemma.v1.webSearchFinished
import io.github.mistvesper.gen.lemma.v1.webSearchStarted
import io.github.mistvesper.lemma.client.AgentStreamEvent
import io.github.mistvesper.lemma.client.ApiFormat
import io.github.mistvesper.lemma.client.ClientContentBlock
import io.github.mistvesper.lemma.client.ClientCustomProvider
import io.github.mistvesper.lemma.client.ClientInputDelivery
import io.github.mistvesper.lemma.client.ClientInputDisposition
import io.github.mistvesper.lemma.client.ClientMessage
import io.github.mistvesper.lemma.client.ClientModel
import io.github.mistvesper.lemma.client.ClientPredefinedProvider
import io.github.mistvesper.lemma.client.ClientQueuedInput
import io.github.mistvesper.lemma.client.ClientSendInputResult
import io.github.mistvesper.lemma.client.ClientToolResult
import io.github.mistvesper.lemma.client.ClientWebProvider
import io.github.mistvesper.lemma.client.ClientWebProviderKind
import io.github.mistvesper.lemma.client.MessageStatus
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

private val AT: Timestamp = Timestamp.newBuilder().setSeconds(12).setNanos(345_000_000).build()
private const val AT_MILLIS = 12_345L

private fun toolCallingModel(format: ApiFormat): Model = model {
    id = "m"
    when (format) {
        ApiFormat.OpenAi -> openaiChat = openaiChatFeatures { tools = true }
        ApiFormat.OpenAiResponses -> openaiResponses = openaiResponsesFeatures { tools = true }
        ApiFormat.Anthropic -> anthropic = anthropicFeatures { tools = true }
        ApiFormat.Gemini -> gemini = geminiFeatures { tools = true }
    }
}

class ProtoMappingTest {

    @Test
    fun providerSourcesMapFormatsAndModelFeatures() {
        val formats = ApiFormat.entries

        assertEquals(
            formats,
            formats.map { format ->
                val mapped = provider {
                    source = ProviderSource.PROVIDER_SOURCE_CUSTOM
                    apiKey = if (format == ApiFormat.OpenAi) "sk-test" else ""
                    apiFormat = format.toProto()
                    models += toolCallingModel(format)
                }
                    .toClient()
                assertEquals(if (format == ApiFormat.OpenAi) "sk-test" else "", mapped.apiKey)
                val custom = mapped.source as ClientCustomProvider
                assertEquals(listOf(ClientModel("m", true)), custom.models)
                custom.apiFormat
            },
        )
        val predefined =
            provider {
                source = ProviderSource.PROVIDER_SOURCE_PREDEFINED
                identifier = "deepseek-anthropic"
                name = "DeepSeek"
                apiFormat = ProtoApiFormat.API_FORMAT_ANTHROPIC
                models += model {
                    id = "deepseek-flash"
                    anthropic = anthropicFeatures { tools = true }
                }
                models += model { id = "deepseek-v4-pro" }
            }
                .toClient()
                .source as ClientPredefinedProvider
        assertEquals(ApiFormat.Anthropic, predefined.apiFormat)
        assertEquals(
            listOf(ClientModel("deepseek-flash", true), ClientModel("deepseek-v4-pro", false)),
            predefined.models,
        )

        assertFailsWith<IllegalArgumentException> {
            provider {
                source = ProviderSource.PROVIDER_SOURCE_CUSTOM
                apiFormat = ProtoApiFormat.API_FORMAT_UNSPECIFIED
            }
                .toClient()
        }
        assertFailsWith<IllegalArgumentException> {
            provider {
                source = ProviderSource.PROVIDER_SOURCE_CUSTOM
                apiFormatValue = 99
            }
                .toClient()
        }
        assertFailsWith<IllegalArgumentException> { provider {}.toClient() }
        assertFailsWith<IllegalArgumentException> { provider { sourceValue = 99 }.toClient() }
    }

    @Test
    fun webProvidersMapEachKindAndRejectUnknownValues() {
        val mapped =
            listOf(
                    WebProvider.Kind.KIND_NATIVE,
                    WebProvider.Kind.KIND_EXA,
                    WebProvider.Kind.KIND_DEEPSEEK,
                )
                .mapIndexed { index, kind ->
                    webProvider {
                        id = "web-$index"
                        this.kind = kind
                        name = "Web $index"
                        enabled = index == 0
                        apiKey = if (index == 1) "sk-exa" else ""
                        searchRank = index
                        fetchRank = 2 - index
                    }
                        .toClient()
                }
        assertEquals(
            listOf(
                ClientWebProvider(
                    "web-0",
                    ClientWebProviderKind.Native,
                    "Web 0",
                    true,
                    "",
                    0,
                    2,
                ),
                ClientWebProvider(
                    "web-1",
                    ClientWebProviderKind.Exa,
                    "Web 1",
                    false,
                    "sk-exa",
                    1,
                    1,
                ),
                ClientWebProvider(
                    "web-2",
                    ClientWebProviderKind.DeepSeek,
                    "Web 2",
                    false,
                    "",
                    2,
                    0,
                ),
            ),
            mapped,
        )
        assertFailsWith<IllegalArgumentException> { webProvider {}.toClient() }
        assertFailsWith<IllegalArgumentException> { webProvider { kindValue = 99 }.toClient() }
    }

    @Test
    fun aMessageWithoutAKnownStatusIsDone() {
        assertEquals(
            listOf(
                MessageStatus.Done,
                MessageStatus.Done,
                MessageStatus.Aborted,
                MessageStatus.Error,
                MessageStatus.Done,
            ),
            (ProtoMessageStatus.entries - ProtoMessageStatus.UNRECOGNIZED).map {
                message { status = it }.toClient().status
            } + message { statusValue = 99 }.toClient().status,
        )
    }

    @Test
    fun messagesMapOrderedContentBlocks() {
        val recorded = message {
            id = "a1"
            parentId = "q1"
            role = "assistant"
            providerId = "openai"
            model = "gpt-4o"
            blocks += contentBlock {
                thinking = thinkingBlock {
                    thinking = "Plan"
                    startedAt = AT
                    finishedAt = AT
                }
            }
            blocks += contentBlock { thinking = thinkingBlock { thinking = "Untimed" } }
            blocks += contentBlock { text = textBlock { text = "Hello" } }
            blocks += contentBlock {
                toolCall = toolCallBlock {
                    id = "c1"
                    name = "bash"
                    arguments = "{}"
                }
            }
            blocks += contentBlock {
                webSearch = webSearchBlock {
                    id = "ws1"
                    query = "lemma"
                }
            }
            blocks += contentBlock {}
            createdAt = AT
        }

        assertEquals(
            ClientMessage(
                id = "a1",
                role = "assistant",
                blocks =
                    listOf(
                        ClientContentBlock.Thinking("Plan", AT_MILLIS, AT_MILLIS),
                        ClientContentBlock.Thinking("Untimed"),
                        ClientContentBlock.Text("Hello"),
                        ClientContentBlock.ToolCall("c1", "bash", "{}"),
                    ),
                providerId = "openai",
                model = "gpt-4o",
                parentId = "q1",
                createdAt = AT_MILLIS,
            ),
            recorded.toClient(),
        )
    }

    @Test
    fun messagesMapToolResultDetailsAndTimestamps() {
        val timed = message {
            id = "t1"
            role = "tool"
            toolResult = toolResult {
                toolCallId = "c0"
                toolName = "bash"
                isError = true
                details = """{"exit_code":1}"""
                startedAt = AT
                finishedAt = AT
            }
        }
            .toClient()
        assertEquals(
            ClientToolResult("c0", "bash", true, """{"exit_code":1}""", AT_MILLIS, AT_MILLIS),
            timed.toolResult,
        )
        assertEquals("bash", timed.toolResult?.toolName)

        val untimed = message {
            id = "t2"
            role = "tool"
            toolResult = toolResult {
                toolCallId = "c2"
                toolName = "read_file"
            }
        }
            .toClient()
        assertEquals(ClientToolResult("c2", "read_file", isError = false), untimed.toolResult)
    }

    @Test
    fun inputDeliveriesAndDispositionsMapCleanly() {
        assertEquals(
            listOf(
                InputDelivery.INPUT_DELIVERY_START,
                InputDelivery.INPUT_DELIVERY_STEER,
                InputDelivery.INPUT_DELIVERY_FOLLOW_UP,
            ),
            ClientInputDelivery.entries.map { it.toProto() },
        )
        assertEquals(
            listOf(
                ClientSendInputResult("m", ClientInputDisposition.Started),
                ClientSendInputResult("m", ClientInputDisposition.Started),
                ClientSendInputResult("m", ClientInputDisposition.QueuedSteer),
                ClientSendInputResult("m", ClientInputDisposition.QueuedFollowUp),
                ClientSendInputResult("m", ClientInputDisposition.Started),
            ),
            listOf(
                    sendInputResponse {
                        messageId = "m"
                        disposition = InputDisposition.INPUT_DISPOSITION_UNSPECIFIED
                    },
                    sendInputResponse {
                        messageId = "m"
                        disposition = InputDisposition.INPUT_DISPOSITION_STARTED
                    },
                    sendInputResponse {
                        messageId = "m"
                        disposition = InputDisposition.INPUT_DISPOSITION_QUEUED_STEER
                    },
                    sendInputResponse {
                        messageId = "m"
                        disposition = InputDisposition.INPUT_DISPOSITION_QUEUED_FOLLOW_UP
                    },
                    sendInputResponse {
                        messageId = "m"
                        dispositionValue = 99
                    },
                )
                .map { it.toClient() },
        )
    }

    @Test
    fun turnAndStepSessionEventsMapCleanly() {
        val events =
            listOf(
                sessionEvent {
                    turnStarted = turnStarted {
                        messageId = "q1"
                        parentId = "a0"
                        content = "Hi"
                        providerId = "openai"
                        model = "gpt-4o"
                    }
                },
                sessionEvent {
                    turnStarted = turnStarted {
                        messageId = "q0"
                        content = "Root"
                        providerId = "openai"
                        model = "gpt-4o"
                    }
                },
                sessionEvent {
                    stepStarted = stepStarted {
                        messageId = "a1"
                        parentId = "q1"
                        providerId = "openai"
                        model = "gpt-4o"
                    }
                },
            )

        assertEquals(
            listOf(
                AgentStreamEvent.TurnStarted(1, "q1", "a0", "Hi", "openai", "gpt-4o", AT_MILLIS),
                AgentStreamEvent.TurnStarted(2, "q0", null, "Root", "openai", "gpt-4o", AT_MILLIS),
                AgentStreamEvent.StepStarted(3, "a1", "q1", "openai", "gpt-4o", AT_MILLIS),
            ),
            events.mapIndexed { idx, ev ->
                ev.toBuilder().setSeq(idx + 1L).setOccurredAt(AT).build().toStreamEvent()
            },
        )
    }

    @Test
    fun blockAndTerminalSessionEventsMapCleanly() {
        val events =
            listOf(
                sessionEvent {
                    blockDelta = blockDelta {
                        blockIndex = 1
                        text = textDelta { content = "Hi" }
                    }
                },
                sessionEvent {
                    blockDelta = blockDelta {
                        blockIndex = 0
                        thinking = thinkingDelta { content = "Hm" }
                    }
                },
                sessionEvent { blockDelta = blockDelta { blockIndex = 2 } },
                sessionEvent { turnDone = turnDone {} },
                sessionEvent { turnAborted = turnAborted {} },
                sessionEvent { turnError = turnError { message = "boom" } },
                sessionEvent {
                    webSearchStarted = webSearchStarted {
                        id = "ws1"
                        query = "lemma"
                    }
                },
                sessionEvent {
                    webSearchFinished = webSearchFinished {
                        id = "ws1"
                        query = "lemma"
                    }
                },
                sessionEvent {},
            )

        assertEquals(
            listOf(
                AgentStreamEvent.TextDelta(1, 1, "Hi", AT_MILLIS),
                AgentStreamEvent.ThinkingDelta(2, 0, "Hm", AT_MILLIS),
                AgentStreamEvent.Unknown(3, AT_MILLIS),
                AgentStreamEvent.TurnDone(4, AT_MILLIS),
                AgentStreamEvent.TurnAborted(5, AT_MILLIS),
                AgentStreamEvent.TurnError(6, "boom", AT_MILLIS),
                AgentStreamEvent.Unknown(7, AT_MILLIS),
                AgentStreamEvent.Unknown(8, AT_MILLIS),
                AgentStreamEvent.Unknown(9, AT_MILLIS),
            ),
            events.mapIndexed { idx, ev ->
                ev.toBuilder().setSeq(idx + 1L).setOccurredAt(AT).build().toStreamEvent()
            },
        )
        assertEquals(
            AgentStreamEvent.TurnDone(5),
            sessionEvent {
                seq = 5
                turnDone = turnDone {}
            }
                .toStreamEvent(),
        )
    }

    @Test
    fun toolSessionEventsMapCleanly() {
        val events =
            listOf(
                sessionEvent {
                    toolCallStarted = toolCallStarted {
                        blockIndex = 1
                        callId = "c1"
                        name = "bash"
                        arguments = "{}"
                    }
                },
                sessionEvent {
                    toolCallUpdated = toolCallUpdated {
                        callId = "c1"
                        outputDelta = "line\n"
                    }
                },
                sessionEvent {
                    toolCallFinished = toolCallFinished {
                        callId = "c1"
                        content = "ok"
                        isError = true
                        details = """{"exit_code":1}"""
                    }
                },
            )

        assertEquals(
            listOf(
                AgentStreamEvent.ToolCallStarted(1, 1, "c1", "bash", "{}", AT_MILLIS),
                AgentStreamEvent.ToolCallUpdated(2, "c1", "line\n", AT_MILLIS),
                AgentStreamEvent.ToolCallFinished(
                    3,
                    "c1",
                    "ok",
                    isError = true,
                    """{"exit_code":1}""",
                    AT_MILLIS,
                ),
            ),
            events.mapIndexed { idx, ev ->
                ev.toBuilder().setSeq(idx + 1L).setOccurredAt(AT).build().toStreamEvent()
            },
        )
    }

    @Test
    fun queueUpdatedSessionEventMapsEachDeliveryKind() {
        val event =
            sessionEvent {
                seq = 4
                occurredAt = AT
                queueUpdated = queueUpdated {
                    items += queuedInput {
                        messageId = "q2"
                        content = "Steer"
                        providerId = "openai"
                        model = "gpt-4o"
                        delivery = InputDelivery.INPUT_DELIVERY_STEER
                    }
                    items += queuedInput {
                        messageId = "q3"
                        delivery = InputDelivery.INPUT_DELIVERY_FOLLOW_UP
                    }
                    items += queuedInput { delivery = InputDelivery.INPUT_DELIVERY_START }
                    items += queuedInput { delivery = InputDelivery.INPUT_DELIVERY_UNSPECIFIED }
                    items += queuedInput { deliveryValue = 99 }
                }
            }
                .toStreamEvent() as AgentStreamEvent.QueueUpdated

        assertEquals(
            listOf(
                ClientQueuedInput("q2", "Steer", "openai", "gpt-4o", ClientInputDelivery.Steer),
                ClientQueuedInput("q3", "", "", "", ClientInputDelivery.FollowUp),
                ClientQueuedInput("", "", "", "", ClientInputDelivery.Start),
                ClientQueuedInput("", "", "", "", ClientInputDelivery.Start),
                ClientQueuedInput("", "", "", "", ClientInputDelivery.Start),
            ),
            event.items,
        )
        val first = event.items.first()
        assertEquals(
            listOf("q2", "Steer", "openai", "gpt-4o", ClientInputDelivery.Steer),
            listOf(first.messageId, first.content, first.providerId, first.model, first.delivery),
        )
    }
}
