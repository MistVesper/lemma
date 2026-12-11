package io.github.mistvesper.lemma.network

import io.github.mistvesper.lemma.client.AgentStreamEvent
import io.github.mistvesper.lemma.client.ApiFormat
import io.github.mistvesper.lemma.client.ClientContentBlock
import io.github.mistvesper.lemma.client.ClientCustomProvider
import io.github.mistvesper.lemma.client.ClientCustomProviderInput
import io.github.mistvesper.lemma.client.ClientCustomProviderPatch
import io.github.mistvesper.lemma.client.ClientInputDelivery
import io.github.mistvesper.lemma.client.ClientInputDisposition
import io.github.mistvesper.lemma.client.ClientMessage
import io.github.mistvesper.lemma.client.ClientMessageTree
import io.github.mistvesper.lemma.client.ClientModel
import io.github.mistvesper.lemma.client.ClientPredefinedProvider
import io.github.mistvesper.lemma.client.ClientPredefinedProviderPatch
import io.github.mistvesper.lemma.client.ClientProvider
import io.github.mistvesper.lemma.client.ClientWebFunction
import io.github.mistvesper.lemma.client.ClientWebProviderKind
import io.github.mistvesper.lemma.client.ClientWebProviderPatch
import io.github.mistvesper.lemma.client.MessageStatus
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import io.github.mistvesper.lemma.client.activePath
import io.github.mistvesper.lemma.engine.ENGINE_BASE_URL
import io.github.mistvesper.lemma.engine.Engine
import java.net.InetAddress
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import mockwebserver3.Dispatcher
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import mockwebserver3.RecordedRequest
import org.junit.Rule
import org.junit.rules.TemporaryFolder

class ConnectLemmaClientTest {

    @get:Rule val dataDir: TemporaryFolder = TemporaryFolder.builder().assureDeletion().build()

    private val vendor = MockWebServer()
    private val vendorCalled = CountDownLatch(1)
    private val release = CountDownLatch(1)
    private val engines = mutableListOf<Engine>()
    private val vendorUrl
        get() = "http://127.0.0.1:${vendor.port}/v1"

    @BeforeTest
    fun setUp() {
        vendor.dispatcher =
            object : Dispatcher() {
                override fun dispatch(request: RecordedRequest): MockResponse = answer(request)
            }
        vendor.start(InetAddress.getByName("127.0.0.1"), 0)
    }

    @AfterTest
    fun tearDown() {
        release.countDown()
        runBlocking { engines.forEach { it.close() } }
        vendor.close()
    }

    @Test
    fun sessionsListMostRecentlyUpdatedFirst() = runTest {
        val client = client()
        val first = client.createSession()
        val second = client.createSession()

        assertEquals(listOf(second.id, first.id), client.listSessions().map { it.id })
    }

    @Test
    fun providersRoundTripThroughCreateUpdateAndDelete() = runTest {
        val client = client()

        val created = client.createCustomProvider(vendorInput("answer"))
        val updated =
            client.updateCustomProvider(
                created.id,
                ClientCustomProviderPatch(
                    name = "Renamed",
                    enabled = false,
                    models =
                        listOf(
                            ClientModel("answer", toolCalling = true),
                            ClientModel("hang", toolCalling = true),
                        ),
                ),
            )
        val listed = client.listProviders()
        client.deleteCustomProvider(created.id)

        assertEquals(
            ClientProvider(
                id = created.id,
                enabled = true,
                apiKey = "sk-1",
                source =
                    ClientCustomProvider(
                        identifier = "vendor",
                        name = "Vendor",
                        apiFormat = ApiFormat.OpenAi,
                        baseUrl = vendorUrl,
                        apiPath = "",
                        models = listOf(ClientModel("answer", toolCalling = true)),
                    ),
            ),
            created,
        )
        assertEquals(
            created
                .withCustom {
                    copy(
                        name = "Renamed",
                        models =
                            listOf(
                                ClientModel("answer", toolCalling = true),
                                ClientModel("hang", toolCalling = true),
                            ),
                    )
                }
                .copy(enabled = false),
            updated,
        )
        assertEquals(listOf(updated), listed.customOnly())
        assertEquals(emptyList(), client.listProviders().customOnly())
        val missing = assertFailsWith<ServiceException> { client.deleteCustomProvider(created.id) }
        assertEquals(ServiceFailure.ProviderNotFound, missing.failure)
    }

    @Test
    fun customProviderModelsKeepToolCallingInEveryApiFormat() = runTest {
        val client = client()
        val requested = listOf(ClientModel("tools", true), ClientModel("plain", false))
        val flipped = requested.map { it.copy(toolCalling = !it.toolCalling) }

        val created =
            ApiFormat.entries.map { format ->
                client.createCustomProvider(
                    vendorInput()
                        .copy(apiFormat = format, identifier = "vendor-$format", models = requested)
                )
            }
        val updated = created.map {
            client.updateCustomProvider(it.id, ClientCustomProviderPatch(models = flipped))
        }

        assertEquals(
            ApiFormat.entries.map { it to requested },
            created.map { it.source as ClientCustomProvider }.map { it.apiFormat to it.models },
        )
        assertEquals(
            ApiFormat.entries.map { it to flipped },
            updated.map { it.source as ClientCustomProvider }.map { it.apiFormat to it.models },
        )
    }

    @Test
    fun predefinedProviderUpdatesOnlyItsUserControlledFields() = runTest {
        val client = client()
        val initial =
            client.listProviders().first {
                (it.source as? ClientPredefinedProvider)?.identifier == "deepseek-anthropic"
            }
        val predefined = initial.source as ClientPredefinedProvider

        assertEquals("deepseek-anthropic", predefined.identifier)
        assertEquals("DeepSeek (Anthropic)", predefined.name)
        assertEquals(ApiFormat.Anthropic, predefined.apiFormat)
        assertEquals(
            listOf("deepseek-flash", "deepseek-v4-pro"),
            predefined.models.map { it.id },
        )
        assertTrue(predefined.models.all { it.toolCalling })
        assertEquals("", initial.apiKey)
        assertFalse(initial.enabled)
        val rejected =
            assertFailsWith<ServiceException> {
                client.updatePredefinedProvider(
                    initial.id,
                    ClientPredefinedProviderPatch(enabled = true),
                )
            }
        assertEquals(ServiceFailure.ProviderKeyRequired, rejected.failure)

        val keyed =
            client.updatePredefinedProvider(
                initial.id,
                ClientPredefinedProviderPatch(apiKey = "sk-deepseek"),
            )
        val updated =
            client.updatePredefinedProvider(
                initial.id,
                ClientPredefinedProviderPatch(enabled = true),
            )

        assertEquals("sk-deepseek", keyed.apiKey)
        assertFalse(keyed.enabled)
        assertEquals("sk-deepseek", updated.apiKey)
        assertTrue(updated.enabled)
    }

    @Test
    fun webProvidersToggleSaveKeysAndReorder() = runTest {
        val client = client()
        val initial = client.listWebProviders()
        val exa = initial.first { it.kind == ClientWebProviderKind.Exa }
        val deepSeek = initial.first { it.kind == ClientWebProviderKind.DeepSeek }
        val native = initial.first { it.kind == ClientWebProviderKind.Native }

        assertTrue(native.enabled)
        assertFalse(exa.enabled)

        val rejected =
            assertFailsWith<ServiceException> {
                client.updateWebProvider(exa.id, ClientWebProviderPatch(enabled = true))
            }
        assertEquals(ServiceFailure.ProviderKeyRequired, rejected.failure)

        val enabledExa =
            client.updateWebProvider(
                exa.id,
                ClientWebProviderPatch(apiKey = "sk-exa", enabled = true),
            )
        assertTrue(enabledExa.enabled)
        assertEquals("sk-exa", enabledExa.apiKey)
        val keyedDeepSeek =
            client.updateWebProvider(deepSeek.id, ClientWebProviderPatch(apiKey = "sk-deepseek"))
        assertEquals("sk-deepseek", keyedDeepSeek.apiKey)
        assertFalse(keyedDeepSeek.enabled)

        val disabledNative =
            client.updateWebProvider(native.id, ClientWebProviderPatch(enabled = false))
        assertFalse(disabledNative.enabled)

        val searchReordered =
            client.setWebProviderOrder(ClientWebFunction.Search, listOf(deepSeek.id, exa.id))
        assertEquals(
            listOf(deepSeek.id, exa.id),
            searchReordered
                .filter { it.kind != ClientWebProviderKind.Native }
                .sortedBy { it.searchRank }
                .map { it.id },
        )

        val fetchReordered =
            client.setWebProviderOrder(
                ClientWebFunction.Fetch,
                listOf(deepSeek.id, native.id, exa.id),
            )
        assertEquals(
            listOf(deepSeek.id, native.id, exa.id),
            fetchReordered.sortedBy { it.fetchRank }.map { it.id },
        )
    }

    @Test
    fun fetchesAndChecksModelsAtTheVendor() = runTest {
        val client = client()
        val provider = client.createCustomProvider(vendorInput("answer"))

        assertEquals(listOf("answer", "hang"), client.fetchModels(provider.id))
        assertEquals("", client.checkProvider(provider.id, "answer"))
        assertEquals("upstream 500: boom", client.checkProvider(provider.id, "broken"))
    }

    @Test
    fun aTurnStreamsTheReplyAndPersistsBothMessages() = runTest {
        val client = client()
        val provider = client.createCustomProvider(vendorInput("answer"))
        val session = client.createSession()

        assertEquals(ClientMessageTree(emptyList()), client.listMessages(session.id))

        val sent =
            client.sendInput(session.id, "hi", provider.id, "answer", ClientInputDelivery.Start)
        assertEquals(ClientInputDisposition.Started, sent.disposition)
        val events = client.watchSession(session.id).toList()
        val tree = client.listMessages(session.id)

        val started = events[0] as AgentStreamEvent.TurnStarted
        val reply = events[1] as AgentStreamEvent.StepStarted
        assertEquals(sent.messageId, started.messageId)
        assertEquals(
            listOf(
                    started,
                    reply,
                    AgentStreamEvent.TextDelta(3, 0, "pong"),
                    AgentStreamEvent.TurnDone(4),
                )
                .map { it.withoutTime() },
            events.map { it.withoutTime() },
        )
        assertTrue(events.all { it.occurredAt != null })
        assertEquals(reply.messageId, tree.leafId)
        assertNull(tree.activeMessageId)
        assertEquals(
            listOf(
                ClientMessage(
                    started.messageId,
                    "user",
                    blocks = listOf(ClientContentBlock.Text("hi")),
                ),
                ClientMessage(
                    reply.messageId,
                    "assistant",
                    blocks = listOf(ClientContentBlock.Text("pong")),
                    providerId = provider.id,
                    model = "answer",
                    parentId = started.messageId,
                ),
            ),
            tree.messages.map { it.copy(createdAt = null) },
        )
        assertTrue(tree.messages.all { it.createdAt != null })
        assertEquals(tree.messages, activePath(tree))
    }

    @Test
    fun aTurnSentAtTheRootBranchesAndTheLeafAndLabelsMove() = runTest {
        val client = client()
        val provider = client.createCustomProvider(vendorInput("answer"))
        val session = client.createSession()
        client.sendInput(session.id, "hi", provider.id, "answer", ClientInputDelivery.Start, null)
        val first = client.watchSession(session.id).toList()
        val branchSent =
            client.sendInput(session.id, "hi", provider.id, "answer", ClientInputDelivery.Start, "")
        client.watchSession(session.id).toList()
        val firstReply = (first[1] as AgentStreamEvent.StepStarted).messageId
        val branchUser = branchSent.messageId
        val tree = client.listMessages(session.id)

        assertEquals(
            listOf(null, null),
            tree.messages.filter { it.role == "user" }.map { it.parentId },
        )
        assertEquals(branchUser, activePath(tree).first().id)
        client.setSessionLeaf(session.id, firstReply)
        assertEquals(firstReply, client.listMessages(session.id).leafId)
        assertEquals("Plan", client.setMessageLabel(session.id, branchUser, "Plan").label)
        assertNull(client.setMessageLabel(session.id, branchUser, null).label)
        client.setSessionLeaf(session.id, null)
        assertNull(client.listMessages(session.id).leafId)
    }

    @Test
    fun aTurnWithAToolCallStreamsAndStoresOrderedBlocksAndDetails() = runTest {
        val client = client()
        val provider = client.createCustomProvider(vendorInput("tool"))
        val session = client.createSession()

        client.sendInput(session.id, "save a note", provider.id, "tool", ClientInputDelivery.Start)
        val events = client.watchSession(session.id).toList()
        val tree = client.listMessages(session.id)
        val messages = tree.messages

        assertEquals(
            listOf(
                "TurnStarted",
                "StepStarted",
                "ThinkingDelta",
                "ToolCallStarted",
                "ToolCallFinished",
                "StepStarted",
                "TextDelta",
                "TurnDone",
            ),
            events.map { it::class.simpleName },
        )
        val call = events[3] as AgentStreamEvent.ToolCallStarted
        val finished = events[4] as AgentStreamEvent.ToolCallFinished
        assertEquals("write_file", call.name)
        assertTrue("a.txt" in call.arguments)
        assertEquals(call.callId to false, finished.callId to finished.isError)
        assertTrue("a.txt" in finished.details)
        assertEquals(listOf("user", "assistant", "tool", "assistant"), messages.map { it.role })
        val (toolStep, result, answer) = messages.drop(1)
        assertEquals(answer.id, tree.leafId)
        assertEquals(listOf(ClientContentBlock.Text("saved")), answer.blocks)
        val toolResult = assertNotNull(result.toolResult)
        assertEquals(call.callId to "write_file", toolResult.toolCallId to toolResult.toolName)
        assertFalse(toolResult.isError)
        assertEquals(finished.details, toolResult.details)
        assertTrue(toolResult.startedAt != null && toolResult.finishedAt != null)
        assertEquals(listOf(ClientContentBlock.Text(finished.content)), result.blocks)
        val thinkingBlock = toolStep.blocks[0] as ClientContentBlock.Thinking
        val callBlock = toolStep.blocks[1] as ClientContentBlock.ToolCall
        assertEquals("plan", thinkingBlock.thinking)
        assertTrue(thinkingBlock.startedAt != null && thinkingBlock.finishedAt != null)
        assertEquals(call.callId to "write_file", callBlock.id to callBlock.name)
        assertEquals(MessageStatus.Done, toolStep.status)
    }

    @Test
    fun aRunningTurnReplaysAfterSeqQueuesInputsAndClosesCleanlyOnceAborted() = runTest {
        val client = client()
        val provider = client.createCustomProvider(vendorInput("hang", "answer"))
        val session = client.createSession()
        val started =
            client.sendInput(session.id, "hi", provider.id, "hang", ClientInputDelivery.Start)
        assertTrue(withContext(Dispatchers.IO) { vendorCalled.await(30, TimeUnit.SECONDS) })
        assertEquals(started.messageId, client.listMessages(session.id).activeMessageId)

        val busy =
            assertFailsWith<ServiceException> {
                client.sendInput(session.id, "busy", provider.id, "hang", ClientInputDelivery.Start)
            }
        assertEquals(ServiceFailure.SessionBusy, busy.failure)

        val follow =
            client.sendInput(
                session.id,
                "follow",
                provider.id,
                "answer",
                ClientInputDelivery.FollowUp,
            )
        val steer =
            client.sendInput(session.id, "steer", provider.id, "answer", ClientInputDelivery.Steer)
        assertEquals(ClientInputDisposition.QueuedFollowUp, follow.disposition)
        assertEquals(ClientInputDisposition.QueuedSteer, steer.disposition)

        val replayed =
            client
                .watchSession(session.id, afterSeq = 1)
                .onEach { event ->
                    if (event is AgentStreamEvent.QueueUpdated && event.items.size == 2) {
                        client.abortSession(session.id)
                    }
                }
                .toList()

        assertEquals(
            listOf("StepStarted", "QueueUpdated", "QueueUpdated", "QueueUpdated", "TurnAborted"),
            replayed.map { it::class.simpleName },
        )
        assertEquals(
            emptyList(),
            client.watchSession(session.id, afterSeq = replayed.last().seq).toList(),
        )
    }

    @Test
    fun sessionsAreRenamedAndDeleted() = runTest {
        val client = client()
        val session = client.createSession()

        val renamed = client.renameSession(session.id, "Trip")
        val listed = client.listSessions()
        client.deleteSession(session.id)

        assertEquals(session.id to "Trip", renamed.id to renamed.title)
        assertTrue(renamed.updatedAt >= session.updatedAt && session.updatedAt > 0)
        assertEquals(listOf(renamed), listed)
        assertEquals(emptyList(), client.listSessions())
        val missing = assertFailsWith<ServiceException> { client.listMessages(session.id) }
        assertEquals(ServiceFailure.SessionNotFound, missing.failure)
        val missingWatch =
            assertFailsWith<ServiceException> { client.watchSession(session.id).toList() }
        assertEquals(ServiceFailure.SessionNotFound, missingWatch.failure)
    }

    @Test
    fun connectionFieldsUpdateAndAnEmptyPatchKeepsTheProvider() = runTest {
        val client = client()
        val created = client.createCustomProvider(vendorInput("answer"))

        val updated =
            client.updateCustomProvider(
                created.id,
                ClientCustomProviderPatch(
                    baseUrl = "https://proxy.example.com/v1",
                    apiKey = "sk-2",
                    apiPath = "/chat",
                ),
            )
        val unchanged = client.updateCustomProvider(created.id, ClientCustomProviderPatch())

        assertEquals(
            created
                .withCustom { copy(baseUrl = "https://proxy.example.com/v1", apiPath = "/chat") }
                .copy(apiKey = "sk-2"),
            updated,
        )
        assertEquals(updated, unchanged)
    }

    @Test
    fun aFailingVendorEndsTheTurnWithItsError() = runTest {
        val client = client()
        val provider = client.createCustomProvider(vendorInput("broken"))
        val session = client.createSession()

        client.sendInput(session.id, "hi", provider.id, "broken", ClientInputDelivery.Start)
        val events = client.watchSession(session.id).toList()

        val last = events.last() as AgentStreamEvent.TurnError
        assertEquals("upstream 500: boom", last.message)
    }

    @Test
    fun anAbortedTurnEndsAsAborted() = runTest {
        val client = client()
        val provider = client.createCustomProvider(vendorInput("hang"))
        val session = client.createSession()

        client.sendInput(session.id, "hi", provider.id, "hang", ClientInputDelivery.Start)
        val events =
            client
                .watchSession(session.id)
                .onEach { event ->
                    if (event is AgentStreamEvent.TurnStarted) {
                        assertTrue(
                            withContext(Dispatchers.IO) { vendorCalled.await(30, TimeUnit.SECONDS) }
                        )
                        client.abortSession(session.id)
                    }
                }
                .toList()

        assertTrue(events.last() is AgentStreamEvent.TurnAborted)
    }

    private suspend fun client(): ConnectLemmaClient {
        val engine = Engine.open(dataDir.newFolder().path).also { engines += it }
        return ConnectLemmaClient(LemmaRpcClient(ENGINE_BASE_URL, engine.transport))
    }

    private fun vendorInput(vararg models: String) =
        ClientCustomProviderInput(
            apiFormat = ApiFormat.OpenAi,
            identifier = "vendor",
            name = "Vendor",
            baseUrl = vendorUrl,
            apiKey = "sk-1",
            models = models.map { ClientModel(it, toolCalling = true) },
        )

    private fun answer(request: RecordedRequest): MockResponse {
        val body = request.body?.utf8().orEmpty()
        return when {
            request.url.encodedPath == "/v1/models" ->
                response(200, "application/json", """{"data":[{"id":"answer"},{"id":"hang"}]}""")
            "\"model\":\"answer\"" in body ->
                response(
                    200,
                    "text/event-stream",
                    sse(
                        """{"choices":[{"delta":{"content":"pong"}}]}""",
                        """{"choices":[{"delta":{},"finish_reason":"stop"}]}""",
                        "[DONE]",
                    ),
                )
            "\"model\":\"tool\"" in body && "\"role\":\"tool\"" in body ->
                response(
                    200,
                    "text/event-stream",
                    sse(
                        """{"choices":[{"delta":{"content":"saved"}}]}""",
                        """{"choices":[{"delta":{},"finish_reason":"stop"}]}""",
                        "[DONE]",
                    ),
                )
            "\"model\":\"tool\"" in body ->
                response(
                    200,
                    "text/event-stream",
                    sse(
                        """{"choices":[{"delta":{"reasoning_content":"plan"}}]}""",
                        """{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call-1",""" +
                            """"function":{"name":"write_file","arguments":""" +
                            """"{\"path\":\"a.txt\",\"content\":\"hi\"}"}}]}}]}""",
                        """{"choices":[{"delta":{},"finish_reason":"tool_calls"}]}""",
                        "[DONE]",
                    ),
                )
            "\"model\":\"hang\"" in body -> {
                vendorCalled.countDown()
                release.await()
                response(500, "text/plain", "released")
            }
            else -> response(500, "text/plain", "boom")
        }
    }
}

private fun List<ClientProvider>.customOnly(): List<ClientProvider> = filter {
    it.source is ClientCustomProvider
}

private val ClientProvider.custom: ClientCustomProvider
    get() = source as ClientCustomProvider

private fun ClientProvider.withCustom(change: ClientCustomProvider.() -> ClientCustomProvider) =
    copy(source = custom.change())

private fun AgentStreamEvent.withoutTime(): AgentStreamEvent =
    when (this) {
        is AgentStreamEvent.TurnStarted -> copy(occurredAt = null)
        is AgentStreamEvent.StepStarted -> copy(occurredAt = null)
        is AgentStreamEvent.TextDelta -> copy(occurredAt = null)
        is AgentStreamEvent.ThinkingDelta -> copy(occurredAt = null)
        is AgentStreamEvent.ToolCallStarted -> copy(occurredAt = null)
        is AgentStreamEvent.ToolCallUpdated -> copy(occurredAt = null)
        is AgentStreamEvent.ToolCallFinished -> copy(occurredAt = null)
        is AgentStreamEvent.QueueUpdated -> copy(occurredAt = null)
        is AgentStreamEvent.TurnDone -> copy(occurredAt = null)
        is AgentStreamEvent.TurnAborted -> copy(occurredAt = null)
        is AgentStreamEvent.TurnError -> copy(occurredAt = null)
        is AgentStreamEvent.Unknown -> copy(occurredAt = null)
    }

private fun response(code: Int, contentType: String, body: String): MockResponse =
    MockResponse.Builder().code(code).setHeader("Content-Type", contentType).body(body).build()

private fun sse(vararg data: String): String = data.joinToString("") { "data: $it\n\n" }
