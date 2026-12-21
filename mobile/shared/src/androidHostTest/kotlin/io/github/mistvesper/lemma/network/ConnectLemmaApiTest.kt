package io.github.mistvesper.lemma.network

import io.github.mistvesper.gen.lemma.v1.ApiFormat
import io.github.mistvesper.gen.lemma.v1.ContentBlock
import io.github.mistvesper.gen.lemma.v1.FailedPrecondition
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.InputDisposition
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.NewModelsRequest
import io.github.mistvesper.gen.lemma.v1.NotFound
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.ProviderSource
import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.SetWebProviderOrderRequest
import io.github.mistvesper.gen.lemma.v1.Unavailable
import io.github.mistvesper.gen.lemma.v1.WebProvider
import io.github.mistvesper.gen.lemma.v1.createProviderRequest
import io.github.mistvesper.gen.lemma.v1.newModelsRequest
import io.github.mistvesper.gen.lemma.v1.newModelsResponse
import io.github.mistvesper.gen.lemma.v1.providerModelsPatch
import io.github.mistvesper.gen.lemma.v1.sendInputRequest
import io.github.mistvesper.gen.lemma.v1.updateProviderRequest
import io.github.mistvesper.gen.lemma.v1.updateWebProviderRequest
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.epochMillis
import io.github.mistvesper.lemma.client.isPredefined
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.engine.Engine
import io.github.mistvesper.lemma.ui.agent.activePath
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
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import mockwebserver3.Dispatcher
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import mockwebserver3.RecordedRequest
import okhttp3.Interceptor
import okio.Buffer
import org.junit.Rule
import org.junit.rules.TemporaryFolder

class ConnectLemmaApiTest {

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
        val api = api()
        val first = api.createSession()
        val second = api.createSession()

        assertEquals(listOf(second.id, first.id), api.listSessions().map { it.id })
    }

    @Test
    fun draftsAreKeptPerSessionUntilClearedOrTheirSessionIsDeleted() = runTest {
        val api = api()
        val session = api.createSession()

        api.setDraft(session.id, "half a thought")
        api.setDraft(null, "next session")
        val stored = api.getDraft(session.id) to api.getDraft(null)
        api.setDraft(null, "")
        api.deleteSession(session.id)
        val late = assertFailsWith<ServiceException> { api.setDraft(session.id, "late") }

        assertEquals("half a thought" to "next session", stored)
        assertEquals("", api.getDraft(null))
        assertEquals("", api.getDraft(session.id))
        assertEquals(
            Failure.KindCase.NOT_FOUND to NotFound.Resource.RESOURCE_SESSION,
            late.failure.kindCase to late.failure.notFound.resource,
        )
    }

    @Test
    fun providersRoundTripThroughCreateUpdateAndDelete() = runTest {
        val api = api()

        val created = api.createProvider(vendorRequest("answer"))
        val updated =
            api.updateProvider(
                updateProviderRequest {
                    id = created.id
                    name = "Renamed"
                    enabled = false
                    models = providerModelsPatch {
                        models += sampleModel("answer")
                        models += sampleModel("hang")
                    }
                }
            )
        val listed = api.listProviders().providersList
        api.deleteProvider(created.id)

        assertEquals(ProviderSource.PROVIDER_SOURCE_CUSTOM, created.source)
        assertEquals("vendor", created.identifier)
        assertEquals("Vendor", created.name)
        assertEquals(ApiFormat.API_FORMAT_OPENAI, created.apiFormat)
        assertEquals(vendorUrl, created.baseUrl)
        assertEquals("", created.apiPath)
        assertEquals("sk-1", created.apiKey)
        assertTrue(created.enabled)
        assertEquals(listOf("answer"), created.modelsList.map { it.id })
        assertEquals("Renamed", updated.name)
        assertFalse(updated.enabled)
        assertEquals(listOf("answer", "hang"), updated.modelsList.map { it.id })
        assertEquals(listOf(updated), listed.customOnly())
        assertEquals(emptyList(), api.listProviders().providersList.customOnly())
        val missing = assertFailsWith<ServiceException> { api.deleteProvider(created.id) }
        assertEquals(
            Failure.KindCase.NOT_FOUND to NotFound.Resource.RESOURCE_PROVIDER,
            missing.failure.kindCase to missing.failure.notFound.resource,
        )
    }

    @Test
    fun newModelsSendsTheFormatBaseUrlAndIdsAndReturnsTheModels() = runTest {
        val created = listOf(sampleModel("answer"), sampleModel("hang", tools = false))
        val server = MockWebServer()
        try {
            server.dispatcher =
                object : Dispatcher() {
                    override fun dispatch(request: RecordedRequest): MockResponse =
                        MockResponse.Builder()
                            .code(200)
                            .setHeader("Content-Type", "application/proto")
                            .body(
                                Buffer()
                                    .write(
                                        newModelsResponse { models.addAll(created) }.toByteArray()
                                    )
                            )
                            .build()
                }
            server.start(InetAddress.getByName("127.0.0.1"), 0)
            val api =
                ConnectLemmaApi(
                    LemmaRpcClient(
                        "http://127.0.0.1:${server.port}",
                        Interceptor { chain -> chain.proceed(chain.request()) },
                    )
                )

            val models =
                api.newModels(ApiFormat.API_FORMAT_ANTHROPIC, vendorUrl, listOf("answer", "hang"))
            val sent = server.takeRequest()

            assertEquals("/lemma.v1.ProviderService/NewModels", sent.url.encodedPath)
            assertEquals(
                newModelsRequest {
                    apiFormat = ApiFormat.API_FORMAT_ANTHROPIC
                    baseUrl = vendorUrl
                    ids.addAll(listOf("answer", "hang"))
                },
                NewModelsRequest.parseFrom(sent.body!!.toByteArray()),
            )
            assertEquals(created, models)
        } finally {
            server.close()
        }
    }

    @Test
    fun predefinedProviderUpdatesOnlyItsUserControlledFields() = runTest {
        val api = api()
        val initial =
            api.listProviders().providersList.first {
                it.isPredefined && it.identifier == "deepseek-anthropic"
            }

        assertEquals("DeepSeek (Anthropic)", initial.name)
        assertEquals(ApiFormat.API_FORMAT_ANTHROPIC, initial.apiFormat)
        assertEquals(
            listOf("deepseek-flash", "deepseek-v4-pro"),
            initial.modelsList.map { it.id },
        )
        assertTrue(initial.modelsList.all { it.capabilities.tools })
        assertEquals("", initial.apiKey)
        assertFalse(initial.enabled)
        val rejected =
            assertFailsWith<ServiceException> {
                api.updateProvider(
                    updateProviderRequest {
                        id = initial.id
                        enabled = true
                    }
                )
            }
        assertEquals(
            Failure.KindCase.FAILED_PRECONDITION to
                FailedPrecondition.Reason.REASON_API_KEY_REQUIRED,
            rejected.failure.kindCase to rejected.failure.failedPrecondition.reason,
        )

        val keyed =
            api.updateProvider(
                updateProviderRequest {
                    id = initial.id
                    apiKey = "sk-deepseek"
                }
            )
        val updated =
            api.updateProvider(
                updateProviderRequest {
                    id = initial.id
                    enabled = true
                }
            )

        assertEquals("sk-deepseek", keyed.apiKey)
        assertFalse(keyed.enabled)
        assertEquals("sk-deepseek", updated.apiKey)
        assertTrue(updated.enabled)
    }

    @Test
    fun webProvidersToggleAndSaveKeys() = runTest {
        val api = api()
        val initial = api.listWebProviders()
        val exa = initial.first { it.kind == WebProvider.Kind.KIND_EXA }
        val deepSeek = initial.first { it.kind == WebProvider.Kind.KIND_DEEPSEEK }
        val native = initial.first { it.kind == WebProvider.Kind.KIND_NATIVE }

        assertTrue(native.enabled)
        assertFalse(exa.enabled)

        val rejected =
            assertFailsWith<ServiceException> {
                api.updateWebProvider(
                    updateWebProviderRequest {
                        id = exa.id
                        enabled = true
                    }
                )
            }
        assertEquals(
            Failure.KindCase.FAILED_PRECONDITION to
                FailedPrecondition.Reason.REASON_API_KEY_REQUIRED,
            rejected.failure.kindCase to rejected.failure.failedPrecondition.reason,
        )

        val enabledExa =
            api.updateWebProvider(
                updateWebProviderRequest {
                    id = exa.id
                    apiKey = "sk-exa"
                    enabled = true
                }
            )
        assertTrue(enabledExa.enabled)
        assertEquals("sk-exa", enabledExa.apiKey)
        val keyedDeepSeek =
            api.updateWebProvider(
                updateWebProviderRequest {
                    id = deepSeek.id
                    apiKey = "sk-deepseek"
                }
            )
        assertEquals("sk-deepseek", keyedDeepSeek.apiKey)
        assertFalse(keyedDeepSeek.enabled)

        val disabledNative =
            api.updateWebProvider(
                updateWebProviderRequest {
                    id = native.id
                    enabled = false
                }
            )
        assertFalse(disabledNative.enabled)
    }

    @Test
    fun webProvidersReorderSearchAndFetchLists() = runTest {
        val api = api()
        val initial = api.listWebProviders()
        val exa = initial.first { it.kind == WebProvider.Kind.KIND_EXA }
        val deepSeek = initial.first { it.kind == WebProvider.Kind.KIND_DEEPSEEK }
        val native = initial.first { it.kind == WebProvider.Kind.KIND_NATIVE }

        val searchReordered =
            api.setWebProviderOrder(
                SetWebProviderOrderRequest.Function.FUNCTION_SEARCH,
                listOf(deepSeek.id, exa.id),
            )
        assertEquals(
            listOf(deepSeek.id, exa.id),
            searchReordered
                .filter { it.kind != WebProvider.Kind.KIND_NATIVE }
                .sortedBy { it.searchRank }
                .map { it.id },
        )

        val fetchReordered =
            api.setWebProviderOrder(
                SetWebProviderOrderRequest.Function.FUNCTION_FETCH,
                listOf(deepSeek.id, native.id, exa.id),
            )
        assertEquals(
            listOf(deepSeek.id, native.id, exa.id),
            fetchReordered.sortedBy { it.fetchRank }.map { it.id },
        )
    }

    @Test
    fun fetchesAndChecksModelsAtTheVendor() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("answer", "broken"))

        assertEquals(listOf("answer", "hang"), api.fetchModels(provider.id))
        api.checkProvider(provider.id, "answer")
        val rejected =
            assertFailsWith<ServiceException> { api.checkProvider(provider.id, "broken") }

        assertEquals(
            Failure.KindCase.UNAVAILABLE to Unavailable.Reason.REASON_PROVIDER_FAILURE,
            rejected.failure.kindCase to rejected.failure.unavailable.reason,
        )
    }

    @Test
    fun aTurnStreamsBatchedFramesPersistsMessagesAndReportsStatuses() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("answer"))
        val session = api.createSession()

        assertTrue(api.listMessages(session.id).messagesList.isEmpty())
        val statusDeferred = async(Dispatchers.IO) { api.watchSessionStatuses().first() }

        val sent =
            api.sendInput(
                sendInputRequest {
                    sessionId = session.id
                    content = "hi"
                    providerId = provider.id
                    model = "answer"
                    delivery = InputDelivery.INPUT_DELIVERY_START
                }
            )
        assertEquals(InputDisposition.INPUT_DISPOSITION_STARTED, sent.disposition)
        val frames = api.watchSession(session.id).toList()
        val events = frames.flatMap { it.eventsList }
        val tree = api.listMessages(session.id)

        val started = events.first { it.kindCase == SessionEvent.KindCase.TURN_STARTED }.turnStarted
        val reply = events.first { it.kindCase == SessionEvent.KindCase.STEP_STARTED }.stepStarted
        assertEquals(sent.messageId, started.messageId)
        assertTrue(frames.any { it.epoch != 0L })
        assertTrue(
            events.any {
                it.kindCase == SessionEvent.KindCase.BLOCK_DELTA &&
                    it.blockDelta.text.content == "pong"
            }
        )
        assertTrue(events.any { it.kindCase == SessionEvent.KindCase.MESSAGE_SETTLED })
        assertEquals(SessionEvent.KindCase.TURN_DONE, events.last().kindCase)
        assertTrue(events.all { it.hasOccurredAt() })
        assertEquals(reply.messageId, tree.leafId)
        assertFalse(tree.hasActiveMessageId())
        assertEquals(
            listOf(
                MessageRole.MESSAGE_ROLE_USER to "hi",
                MessageRole.MESSAGE_ROLE_ASSISTANT to "pong",
            ),
            tree.messagesList.map { it.role to it.blocksList.single().text.text },
        )
        assertTrue(tree.messagesList.all { it.hasCreatedAt() })
        val byId = tree.messagesList.associateBy { it.id }
        assertEquals(tree.messagesList, activePath(byId, emptyList(), tree.leafId))

        val statusBatch = statusDeferred.await()
        assertNotNull(statusBatch)
        assertTrue(statusBatch.changedList.any { it.sessionId == session.id })
    }

    @Test
    fun aTurnSentAtTheRootBranchesAndTheLeafAndLabelsMove() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("answer"))
        val session = api.createSession()
        api.sendInput(
            sendInputRequest {
                sessionId = session.id
                content = "hi"
                providerId = provider.id
                model = "answer"
                delivery = InputDelivery.INPUT_DELIVERY_START
            }
        )
        val firstEvents = api.watchSession(session.id).toList().flatMap { it.eventsList }
        val branchSent =
            api.sendInput(
                sendInputRequest {
                    sessionId = session.id
                    content = "hi"
                    providerId = provider.id
                    model = "answer"
                    delivery = InputDelivery.INPUT_DELIVERY_START
                    fromRoot = true
                }
            )
        api.watchSession(session.id).toList()
        val firstReply =
            firstEvents
                .first { it.kindCase == SessionEvent.KindCase.STEP_STARTED }
                .stepStarted
                .messageId
        val branchUser = branchSent.messageId
        val tree = api.listMessages(session.id)

        assertEquals(
            listOf(false, false),
            tree.messagesList
                .filter { it.role == MessageRole.MESSAGE_ROLE_USER }
                .map { it.hasParentId() },
        )
        val uiPath = activePath(tree.messagesList.associateBy { it.id }, emptyList(), tree.leafId)
        assertEquals(branchUser, uiPath.first().id)
        api.setSessionLeaf(session.id, firstReply)
        assertEquals(firstReply, api.listMessages(session.id).leafId)
        assertEquals("Plan", api.setMessageLabel(session.id, branchUser, "Plan").label)
        assertFalse(api.setMessageLabel(session.id, branchUser, "").hasLabel())
        api.setSessionLeaf(session.id, null)
        assertFalse(api.listMessages(session.id).hasLeafId())
    }

    @Test
    fun aTurnWithAToolCallStreamsAndStoresOrderedBlocksAndDetails() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("tool"))
        val session = api.createSession()

        api.sendInput(
            sendInputRequest {
                sessionId = session.id
                content = "save a note"
                providerId = provider.id
                model = "tool"
                delivery = InputDelivery.INPUT_DELIVERY_START
            }
        )
        val events = api.watchSession(session.id).toList().flatMap { it.eventsList }
        val tree = api.listMessages(session.id)
        val messages = tree.messagesList

        val call =
            events.first { it.kindCase == SessionEvent.KindCase.TOOL_CALL_STARTED }.toolCallStarted
        assertEquals("write_file", call.name)
        assertTrue("a.txt" in call.arguments)
        val settledTool =
            events
                .filter { it.kindCase == SessionEvent.KindCase.MESSAGE_SETTLED }
                .map { it.messageSettled.message }
                .first { it.role == MessageRole.MESSAGE_ROLE_TOOL }
        assertEquals(
            call.callId to false,
            settledTool.toolResult.toolCallId to settledTool.toolResult.isError,
        )
        assertTrue("a.txt" in settledTool.toolResult.details)

        assertEquals(
            listOf(
                MessageRole.MESSAGE_ROLE_USER,
                MessageRole.MESSAGE_ROLE_ASSISTANT,
                MessageRole.MESSAGE_ROLE_TOOL,
                MessageRole.MESSAGE_ROLE_ASSISTANT,
            ),
            messages.map { it.role },
        )
        val (toolStep, result, answer) = messages.drop(1)
        assertEquals(answer.id, tree.leafId)
        assertEquals("saved", answer.blocksList.single().text.text)
        assertEquals(
            call.callId to "write_file",
            result.toolResult.toolCallId to result.toolResult.toolName,
        )
        assertFalse(result.toolResult.isError)
        assertTrue(result.toolResult.hasStartedAt() && result.toolResult.hasFinishedAt())
        assertEquals(ContentBlock.KindCase.THINKING, toolStep.blocksList[0].kindCase)
        assertEquals("plan", toolStep.blocksList[0].thinking.thinking)
        assertEquals(ContentBlock.KindCase.TOOL_CALL, toolStep.blocksList[1].kindCase)
        assertEquals(
            call.callId to "write_file",
            toolStep.blocksList[1].toolCall.id to toolStep.blocksList[1].toolCall.name,
        )
        assertEquals(MessageStatus.MESSAGE_STATUS_DONE, toolStep.status)
    }

    @Test
    fun aRunningTurnReplaysAfterSeqQueuesInputsAndClosesCleanlyOnceAborted() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("hang", "answer"))
        val session = api.createSession()
        suspend fun send(model: String, content: String, delivery: InputDelivery) =
            api.sendInput(inputRequest(session.id, provider.id, model, content, delivery))

        val started = send("hang", "hi", InputDelivery.INPUT_DELIVERY_START)
        assertTrue(withContext(Dispatchers.IO) { vendorCalled.await(30, TimeUnit.SECONDS) })
        assertEquals(started.messageId, api.listMessages(session.id).activeMessageId)

        val busy =
            assertFailsWith<ServiceException> {
                send("hang", "busy", InputDelivery.INPUT_DELIVERY_START)
            }
        assertEquals(
            Failure.KindCase.FAILED_PRECONDITION to FailedPrecondition.Reason.REASON_SESSION_BUSY,
            busy.failure.kindCase to busy.failure.failedPrecondition.reason,
        )

        val follow = send("answer", "follow", InputDelivery.INPUT_DELIVERY_FOLLOW_UP)
        val steer = send("answer", "steer", InputDelivery.INPUT_DELIVERY_STEER)
        assertEquals(InputDisposition.INPUT_DISPOSITION_QUEUED_FOLLOW_UP, follow.disposition)
        assertEquals(InputDisposition.INPUT_DISPOSITION_QUEUED_STEER, steer.disposition)

        var aborted = false
        val replayed =
            api.watchSession(session.id, afterSeq = 1)
                .onEach { frame ->
                    val queuedBoth =
                        frame.eventsList.any {
                            it.kindCase == SessionEvent.KindCase.QUEUE_UPDATED &&
                                it.queueUpdated.itemsCount == 2
                        }
                    if (!aborted && queuedBoth) {
                        aborted = true
                        api.abortSession(session.id)
                    }
                }
                .toList()
                .flatMap { it.eventsList }

        assertEquals(SessionEvent.KindCase.TURN_ABORTED, replayed.last().kindCase)
        assertTrue(
            api.watchSession(session.id, afterSeq = replayed.last().seq)
                .toList()
                .flatMap { it.eventsList }
                .isEmpty()
        )
    }

    private fun inputRequest(
        sessionId: String,
        providerId: String,
        model: String,
        content: String,
        delivery: InputDelivery,
    ) = sendInputRequest {
        this.sessionId = sessionId
        this.providerId = providerId
        this.model = model
        this.content = content
        this.delivery = delivery
    }

    @Test
    fun sessionsAreRenamedAndDeleted() = runTest {
        val api = api()
        val session = api.createSession()

        val renamed = api.renameSession(session.id, "Trip")
        val listed = api.listSessions()
        api.deleteSession(session.id)

        assertEquals(session.id to "Trip", renamed.id to renamed.title)
        assertTrue(renamed.updatedAt.epochMillis() >= session.updatedAt.epochMillis())
        assertTrue(session.updatedAt.epochMillis() > 0L)
        assertEquals(listOf(renamed), listed)
        assertEquals(emptyList(), api.listSessions())
        val missing = assertFailsWith<ServiceException> { api.listMessages(session.id) }
        assertEquals(
            Failure.KindCase.NOT_FOUND to NotFound.Resource.RESOURCE_SESSION,
            missing.failure.kindCase to missing.failure.notFound.resource,
        )
        val missingWatch =
            assertFailsWith<ServiceException> { api.watchSession(session.id).toList() }
        assertEquals(
            Failure.KindCase.NOT_FOUND to NotFound.Resource.RESOURCE_SESSION,
            missingWatch.failure.kindCase to missingWatch.failure.notFound.resource,
        )
    }

    @Test
    fun connectionFieldsUpdateAndAnEmptyPatchKeepsTheProvider() = runTest {
        val api = api()
        val created = api.createProvider(vendorRequest("answer"))

        val updated =
            api.updateProvider(
                updateProviderRequest {
                    id = created.id
                    baseUrl = "https://proxy.example.com/v1"
                    apiKey = "sk-2"
                    apiPath = "/chat"
                }
            )
        val unchanged = api.updateProvider(updateProviderRequest { id = created.id })

        assertEquals("https://proxy.example.com/v1", updated.baseUrl)
        assertEquals("/chat", updated.apiPath)
        assertEquals("sk-2", updated.apiKey)
        assertEquals(updated, unchanged)
    }

    @Test
    fun aFailingVendorEndsTheTurnWithItsError() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("broken"))
        val session = api.createSession()

        api.sendInput(
            sendInputRequest {
                sessionId = session.id
                content = "hi"
                providerId = provider.id
                model = "broken"
                delivery = InputDelivery.INPUT_DELIVERY_START
            }
        )
        val events = api.watchSession(session.id).toList().flatMap { it.eventsList }

        val last = events.last()
        assertEquals(SessionEvent.KindCase.TURN_ERROR, last.kindCase)
        assertEquals(
            Failure.KindCase.UNAVAILABLE to Unavailable.Reason.REASON_PROVIDER_FAILURE,
            last.turnError.failure.kindCase to last.turnError.failure.unavailable.reason,
        )
    }

    @Test
    fun anAbortedTurnEndsAsAborted() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("hang"))
        val session = api.createSession()

        api.sendInput(
            sendInputRequest {
                sessionId = session.id
                content = "hi"
                providerId = provider.id
                model = "hang"
                delivery = InputDelivery.INPUT_DELIVERY_START
            }
        )
        var aborted = false
        val events =
            api.watchSession(session.id)
                .onEach { frame ->
                    if (
                        !aborted &&
                            frame.eventsList.any {
                                it.kindCase == SessionEvent.KindCase.TURN_STARTED
                            }
                    ) {
                        aborted = true
                        assertTrue(
                            withContext(Dispatchers.IO) { vendorCalled.await(30, TimeUnit.SECONDS) }
                        )
                        api.abortSession(session.id)
                    }
                }
                .toList()
                .flatMap { it.eventsList }

        assertEquals(SessionEvent.KindCase.TURN_ABORTED, events.last().kindCase)
    }

    @Test
    fun aSilentTurnKeepsItsStreamOpenPastTenSeconds() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("hang"))
        val session = api.createSession()
        api.sendInput(
            sendInputRequest {
                sessionId = session.id
                content = "hi"
                providerId = provider.id
                model = "hang"
                delivery = InputDelivery.INPUT_DELIVERY_START
            }
        )

        val ended =
            withContext(Dispatchers.IO) {
                withTimeoutOrNull(12.seconds) { api.watchSession(session.id).collect {} }
            }

        assertNull(ended)
    }

    private suspend fun api(): ConnectLemmaApi {
        val engine = Engine.open(dataDir.newFolder().path).also { engines += it }
        return ConnectLemmaApi(LemmaRpcClient(engine.baseUrl, engine.bearerInterceptor))
    }

    private fun vendorRequest(vararg models: String) = createProviderRequest {
        apiFormat = ApiFormat.API_FORMAT_OPENAI
        identifier = "vendor"
        name = "Vendor"
        baseUrl = vendorUrl
        apiKey = "sk-1"
        this.models.addAll(models.map { sampleModel(it) })
    }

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

private fun List<Provider>.customOnly(): List<Provider> = filterNot { it.isPredefined }

private fun response(code: Int, contentType: String, body: String): MockResponse =
    MockResponse.Builder().code(code).setHeader("Content-Type", contentType).body(body).build()

private fun sse(vararg data: String): String = data.joinToString("") { "data: $it\n\n" }
