package io.github.mistvesper.lemma.network

import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.core.AbortSessionRequest
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.BranchTarget
import io.github.mistvesper.lemma.core.ContentBlock
import io.github.mistvesper.lemma.core.CreateProviderRequest
import io.github.mistvesper.lemma.core.EnvVar
import io.github.mistvesper.lemma.core.Failure
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.FieldViolation
import io.github.mistvesper.lemma.core.InputDelivery
import io.github.mistvesper.lemma.core.InputDisposition
import io.github.mistvesper.lemma.core.ListMessagesReply
import io.github.mistvesper.lemma.core.ListMessagesRequest
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderSource
import io.github.mistvesper.lemma.core.Reply
import io.github.mistvesper.lemma.core.Request
import io.github.mistvesper.lemma.core.SendInputReply
import io.github.mistvesper.lemma.core.SendInputRequest
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionControl
import io.github.mistvesper.lemma.core.SessionEvent
import io.github.mistvesper.lemma.core.SessionEventKind
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.core.SetMessageLabelRequest
import io.github.mistvesper.lemma.core.SetSessionLeafRequest
import io.github.mistvesper.lemma.core.TurnOutcome
import io.github.mistvesper.lemma.core.TurnParams
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.core.UpdateWebProviderRequest
import io.github.mistvesper.lemma.core.WatchSessionRequest
import io.github.mistvesper.lemma.core.WebFunction
import io.github.mistvesper.lemma.core.WebProviderKind
import io.github.mistvesper.lemma.core.WebSearchMode
import io.github.mistvesper.lemma.surface.ClientFailure
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.surface.StepLabel
import io.github.mistvesper.lemma.surface.SubmitInput
import io.github.mistvesper.lemma.surface.SurfaceInput
import io.github.mistvesper.lemma.surface.TurnState
import io.github.mistvesper.lemma.surface.TurnTarget
import io.github.mistvesper.lemma.ui.agent.OpenSession
import io.github.mistvesper.lemma.ui.agent.SessionHost
import io.github.mistvesper.lemma.uniffi.LemmaEngine
import java.net.InetAddress
import java.nio.file.Files
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import mockwebserver3.Dispatcher
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import mockwebserver3.RecordedRequest
import org.junit.Rule
import org.junit.rules.TemporaryFolder

class UniffiLemmaApiTest {

    @get:Rule val dataDir: TemporaryFolder = TemporaryFolder.builder().assureDeletion().build()

    private val vendor = MockWebServer()
    private val vendorCalled = CountDownLatch(1)
    private val release = CountDownLatch(1)
    private val engines = mutableListOf<LemmaEngine>()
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
        runBlocking {
            engines.forEach {
                it.shutdown()
                it.close()
            }
        }
        vendor.close()
    }

    @Test
    fun sessionsListMostRecentlyUpdatedFirst() = runTest {
        val api = api()
        val first = api.createSession(emptyList())
        val second = api.createSession(emptyList())

        assertEquals(listOf(second.id, first.id), api.listSessions().map { it.id })
    }

    @Test
    fun draftsAreKeptPerSessionUntilClearedOrTheirSessionIsDeleted() = runTest {
        val api = api()
        val session = api.createSession(emptyList())

        api.setDraft(session.id, "half a thought")
        api.setDraft(null, "next session")
        val stored = api.getDraft(session.id) to api.getDraft(null)
        api.setDraft(null, "")
        api.deleteSession(session.id)
        val late = assertFailsWith<ServiceException> { api.setDraft(session.id, "late") }

        assertEquals("half a thought" to "next session", stored)
        assertEquals("", api.getDraft(null))
        assertEquals("", api.getDraft(session.id))
        assertEquals(FailureReason.SessionNotFound, late.answered().reason)
    }

    @Test
    fun providersRoundTripThroughCreateUpdateAndDelete() = runTest {
        val api = api()

        val created = api.createProvider(vendorRequest("answer"))
        val updated =
            api.updateProvider(
                UpdateProviderRequest(
                    id = created.id,
                    apiFormat = null,
                    name = "Renamed",
                    baseUrl = null,
                    apiKey = null,
                    enabled = false,
                    apiPath = null,
                    modelsPath = null,
                    models = listOf(sampleModel("answer"), sampleModel("hang")),
                )
            )
        val listed = api.listProviders().providers
        api.deleteProvider(created.id)

        assertEquals(ProviderSource.CUSTOM, created.source)
        assertEquals("vendor", created.identifier)
        assertEquals("Vendor", created.name)
        assertEquals(ApiFormat.OPEN_AI_CHAT_COMPLETIONS, created.apiFormat)
        assertEquals(listOf(ApiFormat.OPEN_AI_CHAT_COMPLETIONS), created.formats)
        assertEquals(vendorUrl, created.baseUrl)
        assertEquals("", created.apiPath)
        assertEquals("sk-1", created.apiKey)
        assertTrue(created.enabled)
        assertEquals(listOf("answer"), created.models.map { it.id })
        assertEquals("Renamed", updated.name)
        assertFalse(updated.enabled)
        assertEquals(listOf("answer", "hang"), updated.models.map { it.id })
        assertEquals(listOf(updated), listed.customOnly())
        assertEquals(emptyList(), api.listProviders().providers.customOnly())
        val missing = assertFailsWith<ServiceException> { api.deleteProvider(created.id) }
        assertEquals(FailureReason.ProviderNotFound, missing.answered().reason)
    }

    @Test
    fun predefinedProviderUpdatesOnlyItsUserControlledFields() = runTest {
        val api = api()
        val initial = api.deepSeek()

        assertEquals("DeepSeek", initial.name)
        assertEquals(ApiFormat.OPEN_AI_CHAT_COMPLETIONS, initial.apiFormat)
        assertEquals(
            listOf("deepseek-flash", "deepseek-v4-pro"),
            initial.models.map { it.id },
        )
        assertTrue(initial.models.all { it.capabilities.tools })
        assertEquals("", initial.apiKey)
        assertFalse(initial.enabled)

        val rejected =
            assertFailsWith<ServiceException> {
                api.updateProvider(patch(initial.id, enabled = true))
            }
        assertEquals(FailureReason.ApiKeyRequired, rejected.answered().reason)

        val keyed = api.updateProvider(patch(initial.id, apiKey = "sk-deepseek"))
        val updated = api.updateProvider(patch(initial.id, enabled = true))

        assertEquals("sk-deepseek", keyed.apiKey)
        assertFalse(keyed.enabled)
        assertEquals("sk-deepseek", updated.apiKey)
        assertTrue(updated.enabled)
    }

    @Test
    fun predefinedProviderSwitchesBetweenItsFormatsAndRefusesOthers() = runTest {
        val api = api()
        val id = api.deepSeek().id
        val chat = api.updateProvider(patch(id, apiKey = "sk-deepseek"))

        val messages = api.updateProvider(patch(id, ApiFormat.ANTHROPIC_MESSAGES))
        val refused =
            assertFailsWith<ServiceException> {
                api.updateProvider(patch(id, ApiFormat.GOOGLE_GENERATIVE_AI))
            }
        val switchedBack = api.updateProvider(patch(id, ApiFormat.OPEN_AI_CHAT_COMPLETIONS))

        assertEquals(
            listOf(ApiFormat.OPEN_AI_CHAT_COMPLETIONS, ApiFormat.ANTHROPIC_MESSAGES),
            chat.formats,
        )
        assertEquals(ApiFormat.ANTHROPIC_MESSAGES, messages.apiFormat)
        assertEquals("sk-deepseek", messages.apiKey)
        assertNotEquals(chat.baseUrl, messages.baseUrl)
        val reason = assertIs<FailureReason.InvalidFields>(refused.answered().reason)
        assertEquals(listOf(Field.ProviderApiFormat), reason.v1.map { it.field })
        assertEquals(chat.baseUrl to chat.models, switchedBack.baseUrl to switchedBack.models)
    }

    @Test
    fun webProvidersToggleAndSaveKeys() = runTest {
        val api = api()
        val initial = api.listWebProviders()
        val exa = initial.first { it.kind == WebProviderKind.EXA }
        val deepSeek = initial.first { it.kind == WebProviderKind.DEEP_SEEK }
        val native = initial.first { it.kind == WebProviderKind.NATIVE }

        assertTrue(native.enabled)
        assertFalse(exa.enabled)

        val rejected =
            assertFailsWith<ServiceException> {
                api.updateWebProvider(
                    UpdateWebProviderRequest(id = exa.id, apiKey = null, enabled = true)
                )
            }
        assertEquals(FailureReason.ApiKeyRequired, rejected.answered().reason)

        val enabledExa =
            api.updateWebProvider(
                UpdateWebProviderRequest(id = exa.id, apiKey = "sk-exa", enabled = true)
            )
        assertTrue(enabledExa.enabled)
        assertEquals("sk-exa", enabledExa.apiKey)
        val keyedDeepSeek =
            api.updateWebProvider(
                UpdateWebProviderRequest(id = deepSeek.id, apiKey = "sk-deepseek", enabled = null)
            )
        assertEquals("sk-deepseek", keyedDeepSeek.apiKey)
        assertFalse(keyedDeepSeek.enabled)

        val disabledNative =
            api.updateWebProvider(
                UpdateWebProviderRequest(id = native.id, apiKey = null, enabled = false)
            )
        assertFalse(disabledNative.enabled)
    }

    @Test
    fun webProvidersReorderSearchAndFetchLists() = runTest {
        val api = api()
        val initial = api.listWebProviders()
        val exa = initial.first { it.kind == WebProviderKind.EXA }
        val deepSeek = initial.first { it.kind == WebProviderKind.DEEP_SEEK }
        val native = initial.first { it.kind == WebProviderKind.NATIVE }

        val searchReordered =
            api.setWebProviderOrder(WebFunction.SEARCH, listOf(deepSeek.id, exa.id))
        assertEquals(
            listOf(deepSeek.id, exa.id),
            searchReordered
                .filter { it.kind != WebProviderKind.NATIVE }
                .sortedBy { it.searchRank }
                .map { it.id },
        )

        val fetchReordered =
            api.setWebProviderOrder(WebFunction.FETCH, listOf(deepSeek.id, native.id, exa.id))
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

        assertEquals(FailureReason.ProviderFailure, rejected.answered().reason)
    }

    @Test
    fun aTurnStreamsBatchedFramesPersistsMessagesAndListsItsEnd() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("answer"))
        val session = api.createSession(emptyList())

        assertTrue(api.listMessages(session.id).messages.isEmpty())
        val listing =
            async(Dispatchers.IO) {
                api.watchSessions().first { frame -> frame.sessions.any { it.lastRun != null } }
            }

        val sent =
            api.sendInput(
                inputRequest(session.id, provider.id, "answer", "hi", InputDelivery.START)
            )
        assertEquals(InputDisposition.STARTED, sent.disposition)
        val frames = api.watchSession(session.id).toList()
        val events = frames.flatMap { it.events }
        val tree = api.listMessages(session.id)

        val started = events.kinds<SessionEventKind.TurnStarted>().first().v1
        val reply = events.kinds<SessionEventKind.StepStarted>().first().v1
        assertEquals(sent.messageId, started.messageId)
        assertTrue(frames.any { it.epoch != 0L })
        assertTrue(events.kinds<SessionEventKind.TextDelta>().any { it.v1.content == "pong" })
        assertTrue(events.kinds<SessionEventKind.MessageSettled>().isNotEmpty())
        assertEquals(SessionEventKind.TurnDone, events.last().kind)
        assertTrue(events.all { it.occurredAt > 0L })
        assertEquals(reply.messageId, tree.leafId)
        assertNull(tree.activeMessageId)
        assertEquals(
            listOf(
                MessageRole.USER to "hi",
                MessageRole.ASSISTANT to "pong",
            ),
            tree.messages.map { it.role to it.text() },
        )
        assertTrue(tree.messages.all { it.createdAt > 0L })
        assertEquals(tree.messages, activePath(tree.messages, tree.leafId))

        val listed = listing.await().sessions.single()
        assertEquals(session.id to TurnOutcome.Done, listed.id to listed.lastRun?.outcome)
        assertNull(listed.activeMessageId)
    }

    @Test
    fun aTurnSentAtTheRootBranchesAndTheLeafAndLabelsMove() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("answer"))
        val session = api.createSession(emptyList())
        api.sendInput(inputRequest(session.id, provider.id, "answer", "hi", InputDelivery.START))
        val firstEvents = api.watchSession(session.id).toList().flatMap { it.events }
        val branchSent =
            api.sendInput(
                SendInputRequest(
                    sessionId = session.id,
                    content = "hi",
                    providerId = provider.id,
                    model = "answer",
                    delivery = InputDelivery.START,
                    branch = BranchTarget.Root,
                    webSearchMode = WebSearchMode.TOOL,
                    params = TurnParams.ModelDefaults,
                )
            )
        api.watchSession(session.id).toList()
        val firstReply = firstEvents.kinds<SessionEventKind.StepStarted>().first().v1.messageId
        val branchUser = branchSent.messageId
        val tree = api.listMessages(session.id)

        assertEquals(
            listOf(false, false),
            tree.messages.filter { it.role == MessageRole.USER }.map { it.parentId != null },
        )
        val uiPath = activePath(tree.messages, tree.leafId)
        assertEquals(branchUser, uiPath.first().id)
        api.setSessionLeaf(session.id, firstReply)
        assertEquals(firstReply, api.listMessages(session.id).leafId)
        assertEquals("Plan", api.setMessageLabel(session.id, branchUser, "Plan").label)
        assertNull(api.setMessageLabel(session.id, branchUser, "").label)
        api.setSessionLeaf(session.id, null)
        assertNull(api.listMessages(session.id).leafId)
    }

    @Test
    fun aTurnWithAToolCallStreamsAndStoresOrderedBlocksAndDetails() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("tool"))
        val session = api.createSession(emptyList())

        api.sendInput(
            inputRequest(session.id, provider.id, "tool", "save a note", InputDelivery.START)
        )
        val events = api.watchSession(session.id).toList().flatMap { it.events }
        val tree = api.listMessages(session.id)
        val messages = tree.messages

        val call = events.kinds<SessionEventKind.ToolCallStarted>().first().v1
        assertEquals("write_file", call.name)
        assertTrue("a.txt" in call.arguments)
        val settledTool =
            events
                .kinds<SessionEventKind.MessageSettled>()
                .map { it.v1 }
                .first { it.role == MessageRole.TOOL }
        val settledResult = assertNotNull(settledTool.toolResult)
        assertEquals(call.callId to false, settledResult.toolCallId to settledResult.isError)
        assertTrue("a.txt" in assertNotNull(settledResult.details))

        assertEquals(
            listOf(
                MessageRole.USER,
                MessageRole.ASSISTANT,
                MessageRole.TOOL,
                MessageRole.ASSISTANT,
            ),
            messages.map { it.role },
        )
        val (toolStep, result, answer) = messages.drop(1)
        assertEquals(answer.id, tree.leafId)
        assertEquals("saved", answer.text())
        val storedResult = assertNotNull(result.toolResult)
        assertEquals(call.callId to "write_file", storedResult.toolCallId to storedResult.toolName)
        assertFalse(storedResult.isError)
        assertNotNull(storedResult.startedAt)
        assertNotNull(storedResult.finishedAt)
        val thinking = assertIs<ContentBlock.Thinking>(toolStep.blocks[0])
        val toolCall = assertIs<ContentBlock.ToolCall>(toolStep.blocks[1])
        assertEquals("plan", thinking.v1.thinking)
        assertEquals(call.callId to "write_file", toolCall.v1.id to toolCall.v1.name)
        assertEquals(MessageStatus.DONE, toolStep.status)
    }

    @Test
    fun aRunningTurnReplaysAfterSeqQueuesInputsAndClosesCleanlyOnceAborted() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("hang", "answer"))
        val session = api.createSession(emptyList())
        suspend fun send(model: String, content: String, delivery: InputDelivery) =
            api.sendInput(inputRequest(session.id, provider.id, model, content, delivery))

        val started = send("hang", "hi", InputDelivery.START)
        assertTrue(withContext(Dispatchers.IO) { vendorCalled.await(30, TimeUnit.SECONDS) })
        assertEquals(started.messageId, api.listMessages(session.id).activeMessageId)

        val busy =
            assertFailsWith<ServiceException> {
                send("hang", "busy", InputDelivery.START)
            }
        assertEquals(FailureReason.SessionBusy, busy.answered().reason)

        val follow = send("answer", "follow", InputDelivery.FOLLOW_UP)
        val steer = send("answer", "steer", InputDelivery.STEER)
        assertEquals(InputDisposition.QUEUED_FOLLOW_UP, follow.disposition)
        assertEquals(InputDisposition.QUEUED_STEER, steer.disposition)

        var aborted = false
        val replayed =
            api.watchSession(session.id, afterSeq = 1)
                .onEach { frame ->
                    val queuedBoth =
                        frame.events.kinds<SessionEventKind.QueueUpdated>().any { it.v1.size == 2 }
                    if (!aborted && queuedBoth) {
                        aborted = true
                        api.abortSession(session.id)
                    }
                }
                .toList()
                .flatMap { it.events }

        assertEquals(SessionEventKind.TurnAborted, replayed.last().kind)
        assertTrue(
            api.watchSession(session.id, afterSeq = replayed.last().seq)
                .toList()
                .flatMap { it.events }
                .isEmpty()
        )
    }

    private fun inputRequest(
        sessionId: String,
        providerId: String,
        model: String,
        content: String,
        delivery: InputDelivery,
    ) =
        SendInputRequest(
            sessionId = sessionId,
            content = content,
            providerId = providerId,
            model = model,
            delivery = delivery,
            branch = BranchTarget.ActiveLeaf,
            webSearchMode = WebSearchMode.TOOL,
            params = TurnParams.ModelDefaults,
        )

    @Test
    fun sessionsAreRenamedAndDeleted() = runTest {
        val api = api()
        val session = api.createSession(emptyList())

        val renamed = api.renameSession(session.id, "Trip")
        val listed = api.listSessions()
        api.deleteSession(session.id)

        assertEquals(session.id to "Trip", renamed.id to renamed.title)
        assertTrue(renamed.updatedAt >= session.updatedAt)
        assertTrue(session.updatedAt > 0L)
        assertEquals(listOf(renamed), listed)
        assertEquals(emptyList(), api.listSessions())
        val missing = assertFailsWith<ServiceException> { api.listMessages(session.id) }
        assertEquals(FailureReason.SessionNotFound, missing.answered().reason)
        val missingWatch =
            assertFailsWith<ServiceException> { api.watchSession(session.id).toList() }
        assertEquals(FailureReason.SessionNotFound, missingWatch.answered().reason)
    }

    @Test
    fun aSessionIsBoundToListedDirectoriesOutsideTheDataDirectory() = runTest {
        val data = dataDir.newFolder()
        val host = dataDir.newFolder().toPath()
        listOf("notes", "Code").forEach { Files.createDirectory(host.resolve(it)) }
        val api = UniffiLemmaApi(LemmaEngine.open(data.path).also { engines += it })

        val listed = api.listDirectories(host.toString())
        val (code, notes) = listed.entries.map { it.path }
        val session = api.createSession(listOf(notes))
        val both = api.setSessionDirectories(session.id, listOf(notes, code))
        val refused =
            assertFailsWith<ServiceException> {
                api.setSessionDirectories(session.id, listOf(data.path))
            }
        val kept = api.listSessions().single().directories
        val cleared = api.setSessionDirectories(session.id, emptyList())
        val unlisted = assertFailsWith<ServiceException> { api.listDirectories(data.path) }

        assertEquals(listOf("Code", "notes"), listed.entries.map { it.name })
        assertNotNull(listed.parent)
        assertEquals(listOf(notes), session.directories)
        assertEquals(listOf(code, notes), both.directories)
        assertEquals(FailureReason.DataDirForbidden, refused.answered().reason)
        assertEquals(both.directories, kept)
        assertEquals(emptyList(), cleared.directories)
        assertEquals(FailureReason.DataDirForbidden, unlisted.answered().reason)
        assertTrue(api.listDirectories(null).entries.isNotEmpty())
    }

    @Test
    fun aWorkspaceIsCreatedBoundAndDeletedOnceNoSessionUsesIt() = runTest {
        val api = api()
        assertEquals(emptyList(), api.listWorkspaces())

        val notes = api.createWorkspace(" notes ")
        val drafts = api.createWorkspace("Drafts")
        val taken = assertFailsWith<ServiceException> { api.createWorkspace("notes") }
        val session = api.createSession(listOf(notes.path))
        val used = assertFailsWith<ServiceException> { api.deleteWorkspace("notes") }
        val listed = api.listWorkspaces()
        api.setSessionDirectories(session.id, emptyList())
        api.deleteWorkspace("notes")
        val missing = assertFailsWith<ServiceException> { api.deleteWorkspace("notes") }

        assertEquals("notes", notes.name)
        assertEquals(
            FailureReason.InvalidFields(
                listOf(FieldViolation(Field.WorkspaceName, FieldRule.TAKEN))
            ),
            taken.answered().reason,
        )
        assertEquals(listOf(notes.path), session.directories)
        assertEquals(FailureReason.WorkspaceInUse, used.answered().reason)
        assertEquals(listOf(drafts, notes), listed)
        assertEquals(listOf(drafts), api.listWorkspaces())
        assertEquals(FailureReason.WorkspaceNotFound, missing.answered().reason)
    }

    @Test
    fun theEnvironmentIsStoredAsAWholeAndARefusedOneNamesItsRows() = runTest {
        val api = api()
        val initial = api.getEnvironment()
        assertEquals(null, initial.shell)
        assertEquals(initial.availableShells.first().id, initial.resolvedShell)
        val shell = initial.availableShells.last().id

        val stored =
            api.updateEnvironment(
                shell,
                listOf(" /opt/bin "),
                listOf(EnvVar(" TOKEN ", " a b ")),
            )
        val refused =
            assertFailsWith<ServiceException> {
                api.updateEnvironment(
                    "missing",
                    listOf("/opt/bin", ""),
                    listOf(EnvVar("1ST", "a"), EnvVar("NEXT", "a\u0000b")),
                )
            }

        assertEquals(
            initial.copy(
                shell = shell,
                resolvedShell = shell,
                extraPath = listOf("/opt/bin"),
                variables = listOf(EnvVar("TOKEN", " a b ")),
            ),
            stored,
        )
        assertEquals(
            FailureReason.InvalidFields(
                listOf(
                    FieldViolation(Field.EnvironmentShell, FieldRule.MALFORMED),
                    FieldViolation(Field.EnvironmentPath(1), FieldRule.REQUIRED),
                    FieldViolation(Field.EnvironmentVariableKey(0), FieldRule.MALFORMED),
                    FieldViolation(Field.EnvironmentVariableValue(1), FieldRule.MALFORMED),
                )
            ),
            refused.answered().reason,
        )
        assertEquals(stored, api.getEnvironment())
    }

    @Test
    fun connectionFieldsUpdateAndAnEmptyPatchKeepsTheProvider() = runTest {
        val api = api()
        val created = api.createProvider(vendorRequest("answer"))

        val updated =
            api.updateProvider(
                UpdateProviderRequest(
                    id = created.id,
                    apiFormat = null,
                    name = null,
                    baseUrl = "https://proxy.example.com/v1",
                    apiKey = "sk-2",
                    enabled = null,
                    apiPath = "/chat",
                    modelsPath = null,
                    models = null,
                )
            )
        val unchanged =
            api.updateProvider(
                UpdateProviderRequest(
                    id = created.id,
                    apiFormat = null,
                    name = null,
                    baseUrl = null,
                    apiKey = null,
                    enabled = null,
                    apiPath = null,
                    modelsPath = null,
                    models = null,
                )
            )

        assertEquals("https://proxy.example.com/v1", updated.baseUrl)
        assertEquals("/chat", updated.apiPath)
        assertEquals("sk-2", updated.apiKey)
        assertEquals(updated, unchanged)
    }

    @Test
    fun aFailingVendorEndsTheTurnWithItsError() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("broken"))
        val session = api.createSession(emptyList())

        api.sendInput(inputRequest(session.id, provider.id, "broken", "hi", InputDelivery.START))
        val events = api.watchSession(session.id).toList().flatMap { it.events }

        val last = assertIs<SessionEventKind.TurnError>(events.last().kind)
        assertEquals(FailureReason.ProviderFailure, last.v1.reason)
    }

    @Test
    fun anAbortedTurnEndsAsAborted() = runTest {
        val api = api()
        val provider = api.createProvider(vendorRequest("hang"))
        val session = api.createSession(emptyList())

        api.sendInput(inputRequest(session.id, provider.id, "hang", "hi", InputDelivery.START))
        var aborted = false
        val events =
            api.watchSession(session.id)
                .onEach { frame ->
                    if (
                        !aborted && frame.events.kinds<SessionEventKind.TurnStarted>().isNotEmpty()
                    ) {
                        aborted = true
                        assertTrue(
                            withContext(Dispatchers.IO) { vendorCalled.await(30, TimeUnit.SECONDS) }
                        )
                        api.abortSession(session.id)
                    }
                }
                .toList()
                .flatMap { it.events }

        assertEquals(SessionEventKind.TurnAborted, events.last().kind)
    }

    @Test
    fun aWatchCancelledWhileItsNextIsPendingCanBeSubscribedAgain() = runTest {
        val api = api()
        val session = api.createSession(emptyList())

        val pending = launch(Dispatchers.IO) { api.watchSessions().collect {} }
        withContext(Dispatchers.IO) { delay(500) }
        pending.cancelAndJoin()

        assertEquals(listOf(session.id), api.listSessions().map { it.id })
    }

    @Test
    fun controlOfASessionIsGivenUpAndTakenAgain() = runTest {
        val api = api()
        val session = api.createSession(emptyList())
        val created = api.listSessions().single().control

        api.releaseControl(session.id)
        val released = api.listSessions().single().control
        val taken = api.takeControl(session.id).control

        assertEquals(
            listOf(SessionControl.YOURS, SessionControl.FREE, SessionControl.YOURS),
            listOf(created, released, taken),
        )
    }

    @Test
    fun anOpenSessionRunsATurnOfTheEngineToItsEnd() = runBlocking {
        val api = api()
        val provider = api.createProvider(vendorRequest("tool"))
        val failures = mutableListOf<ClientFailure>()
        val host =
            object : SessionHost {
                override fun replaceDraft(sessionId: String, text: String) = Unit

                override fun restoreDraft(sessionId: String, text: String) = Unit

                override fun dropUnsavedDraft(sessionId: String) = Unit

                override suspend fun awaitSavedDraft(sessionId: String) = Unit

                override fun notify(failure: ClientFailure) {
                    failures += failure
                }
            }
        val lane = Dispatchers.Default.limitedParallelism(1)
        val session =
            OpenSession(
                id = api.createSession(emptyList()).id,
                api = api,
                parent = this,
                lane = lane,
                host = host,
                after = null,
            )
        val target =
            TurnTarget(
                ModelChoice(provider.id, "tool"),
                WebSearchMode.TOOL,
                TurnParams.ModelDefaults,
            )

        session.apply(SurfaceInput.Load)
        session.apply(SurfaceInput.Submit(SubmitInput("save a note", target)))
        withTimeout(30_000) {
            while (session.turns.none { it.state != TurnState.Open }) delay(10)
        }
        val turn = session.turns.single()
        val rows = session.tree()
        session.close()

        assertEquals(TurnState.Done, turn.state)
        assertEquals("saved", turn.reply?.text)
        assertEquals(listOf(StepLabel.Thinking, StepLabel.Write), turn.steps.map { it.label })
        assertEquals(listOf(turn.questionId, turn.reply?.messageId), rows.map { it.id })
        assertEquals(emptyList(), failures)
    }

    @Test
    fun aShutDownEngineAnswersWithEngineDisconnectedAndItsDataDirectoryReopens() = runTest {
        val directory = dataDir.newFolder().path
        val engine = LemmaEngine.open(directory).also { engines += it }
        val api = UniffiLemmaApi(engine)
        val session = api.createSession(emptyList())

        engine.shutdown()

        val failure = assertFailsWith<ServiceException> { api.listSessions() }
        assertEquals(ClientFailure.EngineDisconnected, failure.failure)

        val reopened = LemmaEngine.open(directory).also { engines += it }
        assertEquals(
            listOf(session.id),
            UniffiLemmaApi(reopened).listSessions().map { it.id },
        )
    }

    private suspend fun api(): UniffiLemmaApi {
        val engine = LemmaEngine.open(dataDir.newFolder().path).also { engines += it }
        return UniffiLemmaApi(engine)
    }

    private fun vendorRequest(vararg models: String) =
        CreateProviderRequest(
            identifier = "vendor",
            name = "Vendor",
            apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
            baseUrl = vendorUrl,
            apiKey = "sk-1",
            apiPath = "",
            modelsPath = "",
            models = models.map { sampleModel(it) },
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

/** The built-in DeepSeek provider. */
private suspend fun UniffiLemmaApi.deepSeek(): Provider =
    listProviders().providers.first {
        it.source == ProviderSource.PREDEFINED && it.identifier == "deepseek"
    }

/** A request that changes only the given fields of provider [id]. */
private fun patch(
    id: String,
    apiFormat: ApiFormat? = null,
    apiKey: String? = null,
    enabled: Boolean? = null,
) =
    UpdateProviderRequest(
        id = id,
        apiFormat = apiFormat,
        name = null,
        baseUrl = null,
        apiKey = apiKey,
        enabled = enabled,
        apiPath = null,
        modelsPath = null,
        models = null,
    )

private fun List<Provider>.customOnly(): List<Provider> = filterNot {
    it.source == ProviderSource.PREDEFINED
}

private inline fun <reified T : SessionEventKind> List<SessionEvent>.kinds(): List<T> = map {
    it.kind
}
    .filterIsInstance<T>()

private fun Message.text(): String = assertIs<ContentBlock.Text>(blocks.single()).v1

private fun ServiceException.answered(): Failure = assertIs<ClientFailure.Answered>(failure).v1

/** The sessions of the first frame of a new watch. */
private suspend fun UniffiLemmaApi.listSessions(): List<Session> = watchSessions().first().sessions

private suspend fun UniffiLemmaApi.listMessages(sessionId: String): ListMessagesReply =
    assertIs<Reply.ListMessages>(call(Request.ListMessages(ListMessagesRequest(sessionId)))).v1

private suspend fun UniffiLemmaApi.setSessionLeaf(sessionId: String, leafId: String?) {
    call(Request.SetSessionLeaf(SetSessionLeafRequest(sessionId, leafId)))
}

private suspend fun UniffiLemmaApi.setMessageLabel(
    sessionId: String,
    messageId: String,
    label: String,
): Message {
    val request = SetMessageLabelRequest(sessionId, messageId, label)
    return assertIs<Reply.SetMessageLabel>(call(Request.SetMessageLabel(request))).v1
}

private suspend fun UniffiLemmaApi.sendInput(request: SendInputRequest): SendInputReply =
    assertIs<Reply.SendInput>(call(Request.SendInput(request))).v1

private suspend fun UniffiLemmaApi.abortSession(sessionId: String) {
    call(Request.AbortSession(AbortSessionRequest(sessionId)))
}

private fun UniffiLemmaApi.watchSession(
    sessionId: String,
    afterSeq: Long = 0L,
): Flow<SessionFrame> = watchSession(WatchSessionRequest(sessionId, afterSeq, epoch = 0L))

/** The messages from the root to [leafId]. */
private fun activePath(messages: List<Message>, leafId: String?): List<Message> {
    val byId = messages.associateBy { it.id }
    return generateSequence(byId[leafId]) { byId[it.parentId] }.toList().asReversed()
}

private fun response(code: Int, contentType: String, body: String): MockResponse =
    MockResponse.Builder().code(code).setHeader("Content-Type", contentType).body(body).build()

private fun sse(vararg data: String): String = data.joinToString("") { "data: $it\n\n" }
