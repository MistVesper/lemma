package io.github.mistvesper.lemma.ui.agent

import android.content.ClipboardManager
import android.os.Looper
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasAnySibling
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isSelectable
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.text.AnnotatedString
import androidx.lifecycle.SavedStateHandle
import androidx.test.espresso.Espresso
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.at
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.failure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.sampleEndpoint
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageSettled
import io.github.mistvesper.lemma.client.sampleMessageTree
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleQueueUpdated
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.client.sampleStepStarted
import io.github.mistvesper.lemma.client.sampleTextDelta
import io.github.mistvesper.lemma.client.sampleThinkingDelta
import io.github.mistvesper.lemma.client.sampleToolCallStarted
import io.github.mistvesper.lemma.client.sampleToolCallUpdated
import io.github.mistvesper.lemma.client.sampleToolMessage
import io.github.mistvesper.lemma.client.sampleTurnAborted
import io.github.mistvesper.lemma.client.sampleTurnDone
import io.github.mistvesper.lemma.client.sampleTurnError
import io.github.mistvesper.lemma.client.sampleTurnFrame
import io.github.mistvesper.lemma.client.sampleTurnStarted
import io.github.mistvesper.lemma.client.sampleWatchFrame
import io.github.mistvesper.lemma.client.withEndpoints
import io.github.mistvesper.lemma.client.withText
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.BranchTarget
import io.github.mistvesper.lemma.core.ContentBlock
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.InputDelivery
import io.github.mistvesper.lemma.core.InputDisposition
import io.github.mistvesper.lemma.core.ListMessagesReply
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.QueueDelivery
import io.github.mistvesper.lemma.core.QueuedInput
import io.github.mistvesper.lemma.core.SendInputReply
import io.github.mistvesper.lemma.core.SendInputRequest
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionControl
import io.github.mistvesper.lemma.core.SessionEventKind
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.core.WebSearchSource
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.data.inMemoryPreferences
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.surface.StepDetail
import io.github.mistvesper.lemma.surface.StepLabel
import io.github.mistvesper.lemma.surface.TurnState
import io.github.mistvesper.lemma.surface.WebDetail
import io.github.mistvesper.lemma.theme.LemmaTheme
import java.time.Duration
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Clock
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.consumeAsFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

private const val TALL_SCREEN = "w411dp-h891dp"
private const val INTERRUPTED_TEXT = "The reply was interrupted. Try again."
private const val PROVIDER_FAILURE_TEXT =
    "The provider failed or is overloaded. Try again or switch models."
private const val API_KEY_TEXT = "The API key is invalid. Update it in the provider settings."
private const val CONTENT_FILTERED_TEXT = "The provider's content policy stopped this reply"

@RunWith(RobolectricTestRunner::class)
class SessionStageTest {

    @get:Rule val compose = createComposeRule()

    private val api =
        FakeLemmaApi().apply {
            onListProviders = { listOf(sampleProvider("openai", "gpt-4o")) }
            onSendInput = { req ->
                if (req.delivery == InputDelivery.START) {
                    SendInputReply(
                        messageId = "q${calls.count { it.name == "sendInput" }}",
                        disposition = InputDisposition.STARTED,
                    )
                } else {
                    SendInputReply(
                        messageId = "queued",
                        disposition = InputDisposition.QUEUED_FOLLOW_UP,
                    )
                }
            }
        }
    private var providerRequests = 0
    private val openedEndpoints = mutableListOf<String>()
    private val unreachable = "Connection failed. Try again."
    private val interrupted = failure(FailureReason.ReplyInterrupted, "upstream closed")
    private val providerFailure = failure(FailureReason.ProviderFailure, "upstream 500")
    private val keyFailure = failure(FailureReason.ApiKeyInvalid)
    private val elapsedTime =
        SemanticsMatcher("shows the elapsed time") { node ->
            node.config
                .getOrElse(SemanticsProperties.Text) { emptyList() }
                .any { it.text.matches(Regex("""\d+\.\ds""")) }
        }

    private fun showStage(): AgentViewModel {
        val viewModel =
            AgentViewModel(
                api = api,
                settings = SettingsRepository(inMemoryPreferences()),
                savedState = SavedStateHandle(),
                defaultDispatcher = Dispatchers.Main.immediate,
            )
        compose.setContent {
            LemmaTheme {
                SessionStage(
                    viewModel = viewModel,
                    sessionTitle = null,
                    createSession = api::createSession,
                    onOpenDrawer = {},
                    onManageProviders = { providerRequests++ },
                    onOpenEndpoint = { openedEndpoints += it },
                )
            }
        }
        return viewModel
    }

    private fun elapsedSeconds(): Double =
        compose
            .onNode(elapsedTime)
            .fetchSemanticsNode()
            .config[SemanticsProperties.Text]
            .first()
            .text
            .removeSuffix("s")
            .toDouble()

    private fun lastSendRequest(): SendInputRequest =
        api.calls.last { it.name == "sendInput" }.args.single() as SendInputRequest

    private fun send(text: String) {
        compose.onNode(hasSetTextAction()).performTextInput(text)
        compose.onNodeWithContentDescription("Send").performClick()
    }

    private fun waitForText(text: String) {
        compose.waitUntil(timeoutMillis = 5_000) {
            compose.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
        }
    }

    /** Opens a session once its messages show. */
    private fun openSession(viewModel: AgentViewModel) {
        compose.runOnIdle { viewModel.selectSession(sampleSession("trip", "Trip")) }
        compose.waitUntil { viewModel.openSession?.turns?.isNotEmpty() == true }
    }

    private fun userMessage(
        id: String,
        text: String,
        parentId: String? = null,
        label: String? = null,
    ) = sampleMessage(id, MessageRole.USER, parentId = parentId).withText(text).copy(label = label)

    private fun reply(
        id: String,
        parentId: String,
        content: String = "",
        blocks: List<ContentBlock> =
            if (content.isEmpty()) emptyList() else listOf(ContentBlock.Text(content)),
    ) =
        sampleMessage(id, MessageRole.ASSISTANT, OPENAI_ENDPOINT, "gpt-4o", parentId)
            .copy(blocks = blocks)

    private fun toolOutput(
        id: String,
        parentId: String,
        callId: String,
        content: String,
        details: String = "",
    ) =
        sampleToolMessage(id, parentId, callId, content = content) {
            copy(details = if (details.isNotEmpty()) details else this.details)
        }

    @Test
    fun sessionSheetSaverRoundTripsLightweightIdsAndOpenUriSafelySwallowsErrors() {
        val sheets =
            listOf(
                SessionSheet.None,
                SessionSheet.ModelPicker,
                SessionSheet.Tree,
                SessionSheet.Usage,
                SessionSheet.Directories,
                SessionSheet.Step("step-1"),
                SessionSheet.Code("msg-1", 3),
            )
        for (sheet in sheets) {
            assertEquals(sheet, decodeSessionSheet(encodeSessionSheet(sheet)))
        }
        assertEquals(SessionSheet.None, decodeSessionSheet("code:bad:msg"))
        assertEquals(SessionSheet.None, decodeSessionSheet("code:1:"))
        assertEquals(SessionSheet.None, decodeSessionSheet("unknown"))

        val reply = replyViewOf("a1", "Intro\n\n```kotlin\nval x = 1\n```")
        val turns = listOf(turnViewOf("q1", TurnState.Done, reply))
        assertEquals(ResolvedCodeBlock("val x = 1", "kotlin"), findCodeBlock(turns, "a1", 1))
        assertNull(findCodeBlock(turns, "a1", 0))
        assertNull(findCodeBlock(turns, "missing", 1))

        val brokenHandler =
            object : UriHandler {
                override fun openUri(uri: String) {
                    throw IllegalArgumentException("bad uri: $uri")
                }
            }
        assertFalse(openUriSafely(brokenHandler, "not-a-uri"))
        assertFalse(openUriSafely(brokenHandler, "https://example.com"))
    }

    @Test
    fun aReplyShowsItsThinkingAndToolCallsInOneTimelineWhoseStepsOpenTheirDetails() {
        val toolStep =
            stepOf(
                "a1",
                "q1",
                thinkingOf("Need the date\n\nCheck the clock"),
                callOf("c1", "shell", """{"cmd":"date"}"""),
            )
        val failed = reply("a2", "t1").copy(status = MessageStatus.ERROR, failure = interrupted)
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleTurnFrame(
                    askOf("q1", text = "What day is it?"),
                    toolStep,
                    toolOutput("t1", "a1", "c1", "Fri"),
                    failed,
                    end = SessionEventKind.TurnError(interrupted),
                )
            )
        }
        showStage()

        send("What day is it?")

        compose.onAllNodesWithText(INTERRUPTED_TEXT).assertCountEquals(1)
        compose.onNodeWithText("Check the clock").assertDoesNotExist()
        compose.onNodeWithText("Thought · Ran {\"cmd\":\"date\"}").performClick()
        compose.onNodeWithText("2 steps").performScrollTo().assertIsDisplayed()
        compose.onNodeWithText("Need the date").performClick()
        compose.onNodeWithText("Step details").assertIsDisplayed()
        compose.onNodeWithText("Check the clock").assertIsDisplayed()

        Espresso.pressBack()
        compose.onNodeWithText("Step details").assertDoesNotExist()
        compose.onNodeWithText("{\"cmd\":\"date\"}").performClick()
        compose.onNodeWithText("Step details").assertIsDisplayed()
        compose.onAllNodesWithText("{\"cmd\":\"date\"}").assertCountEquals(2)
        compose.onNodeWithText("Fri").assertIsDisplayed()
    }

    @Test
    fun aSettledReplyCopiesItsTextAndNamesItsModel() {
        api.onWatchSession = { _, _, _ ->
            flowOf(sampleTurnFrame(askOf("q1", text = "Hi"), reply("a1", "q1", "Hello there")))
        }
        showStage()

        send("Hi")

        compose.onNode(hasText("gpt-4o") and hasAnySibling(hasText("· openai"))).assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy").performClick()
        compose.onNodeWithContentDescription("Copied").assertIsDisplayed()
        val clipboard =
            RuntimeEnvironment.getApplication().getSystemService(ClipboardManager::class.java)
        assertEquals("Hello there", clipboard.primaryClip?.getItemAt(0)?.text.toString())
        compose.mainClock.advanceTimeBy(2_000)
        compose.onNodeWithContentDescription("Copy").assertIsDisplayed()
        compose.onNodeWithContentDescription("Regenerate").performClick()
        assertEquals(2, api.calls.count { it.name == "sendInput" })
    }

    @Test
    fun theUsageButtonShowsTheContextAndOpensTheTokensOfEveryReply() {
        api.onListMessages = { usedTree() }
        openSession(showStage())

        compose.onNodeWithText("20k / 1M context").performClick()

        compose.onNodeWithText("Token usage").assertIsDisplayed()
        for ((label, tokens) in
            listOf(
                "Input" to "32.3k",
                "Cache read" to "8k",
                "Output" to "1.3k",
                "Reasoning" to "500",
            )) {
            compose.onNode(hasText(label) and hasText(tokens)).assertIsDisplayed()
        }
        compose.onNodeWithText("Cache write").assertDoesNotExist()
        compose.onAllNodesWithText("20k / 1M context").assertCountEquals(2)
        Espresso.pressBack()
        compose.onNodeWithText("Token usage").assertDoesNotExist()
    }

    @Test
    fun theUsageButtonShowsTheTotalWhileNoModelTellsItsContextWindow() {
        api.onListProviders = { emptyList() }
        api.onListMessages = { usedTree() }
        openSession(showStage())

        compose.onNodeWithText("32.3k in · 1.3k out").performClick()

        compose.onNodeWithText("Token usage").assertIsDisplayed()
        compose.onNodeWithText("context", substring = true).assertDoesNotExist()
    }

    @Test
    fun aSessionWithoutReportedTokensHasNoUsageButton() {
        api.onListMessages = {
            sampleMessageTree(listOf(userMessage("q1", "Hi"), reply("a1", "q1", "Hello")))
        }
        openSession(showStage())

        compose.onNodeWithText("Hello").assertIsDisplayed()
        compose.onNodeWithText("context", substring = true).assertDoesNotExist()
        compose.onNodeWithText(" in · ", substring = true).assertDoesNotExist()
    }

    /** Two turns whose replies reported their tokens, the first one those read from a cache. */
    private fun usedTree(): ListMessagesReply =
        sampleMessageTree(
            listOf(
                userMessage("q1", "Hi"),
                reply("a1", "q1", "Hello")
                    .copy(usage = usageOf(input = 12_345, output = 300, cacheRead = 8_000)),
                userMessage("q2", "More", parentId = "a1"),
                reply("a2", "q2", "Sure")
                    .copy(usage = usageOf(input = 20_000, output = 1_000, reasoning = 500)),
            )
        )

    @Test
    @Config(qualifiers = TALL_SCREEN)
    fun aCodeBlockInAReplyOpensInASheetTitledWithItsLanguage() {
        val answer = "Run:\n\n```kotlin\nval x = 1\n```\n\nThen:\n\n```\nls -la\n```\n\nDone."
        api.onWatchSession = { _, _, _ ->
            flowOf(sampleTurnFrame(askOf("q1", text = "How?"), reply("a1", "q1", answer)))
        }
        showStage()

        send("How?")

        val openKotlin = hasText("Open") and hasAnySibling(hasText("kotlin"))
        compose.onNode(openKotlin).performScrollTo().performClick()
        compose.onAllNodesWithText("kotlin").assertCountEquals(2)
        compose.onAllNodesWithText("val x = 1", substring = true).assertCountEquals(2)
        Espresso.pressBack()
        compose.onAllNodesWithText("val x = 1", substring = true).assertCountEquals(1)

        compose.onNode(hasText("Open") and !hasAnySibling(hasText("kotlin"))).performClick()
        compose.onNodeWithText("Code").assertIsDisplayed()
        compose.onAllNodesWithText("ls -la", substring = true).assertCountEquals(2)
    }

    @Test
    fun aStepThatStreamsNothingYetShowsThatTheModelThinks() {
        val frames = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showStage()

        send("Hello")
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Hello"),
                sampleMessageSettled(2, askOf("q1", text = "Hello")),
                sampleMessageSettled(3, stepOf("a1", "q1", callOf("c1", "shell", "{}"))),
                sampleToolCallStarted(4, 0, "c1", "shell", "{}"),
            )
        )
        compose.onNodeWithText("Ran {}").assertIsDisplayed()

        frames.trySend(
            sampleWatchFrame(
                sampleMessageSettled(5, toolOutput("t1", "a1", "c1", "ok")),
                sampleStepStarted(6, "a2", "t1"),
            )
        )
        compose.onNodeWithText("Thinking…").assertIsDisplayed()
        frames.trySend(sampleWatchFrame(sampleTurnAborted(7)))
        compose.onNodeWithText("Generation stopped").assertIsDisplayed()
    }

    @Test
    fun aFailureOutsideATurnShowsAsASnackbarThatGoesAway() {
        api.onGetDraft = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = showStage()

        compose.onNodeWithText(unreachable).assertIsDisplayed()
        compose.onNodeWithText("Retry", substring = true).assertDoesNotExist()
        compose.mainClock.advanceTimeBy(5_000)

        compose.onNodeWithText(unreachable).assertDoesNotExist()
        assertNull(viewModel.error)
    }

    @Test
    fun aFailureWithADetailOffersToCopyItFromTheSnackbar() {
        api.onGetDraft = { throw ServiceException(generalFailure("db: closed")) }
        showStage()

        compose.onNodeWithText("Internal error").assertIsDisplayed()
        compose.onNodeWithText("Copy details").performClick()

        val clipboard =
            RuntimeEnvironment.getApplication().getSystemService(ClipboardManager::class.java)
        compose.waitUntil { clipboard.primaryClip != null }
        assertEquals("db: closed", clipboard.primaryClip?.getItemAt(0)?.text.toString())
    }

    @Test
    fun aFailureWithoutADetailOffersNoCopy() {
        api.onGetDraft = { throw ServiceException(engineDisconnectedFailure()) }
        showStage()

        compose.onNodeWithText(unreachable).assertIsDisplayed()
        compose.onNodeWithText("Copy details").assertDoesNotExist()
    }

    @Test
    fun providersThatCannotLoadShowWhyUntilARetryLoadsThem() {
        val listed = api.onListProviders
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = showStage()

        compose.mainClock.advanceTimeBy(10_000)
        compose.onNodeWithText(unreachable).assertIsDisplayed()
        compose.onNodeWithText("Type a message…").assertIsDisplayed()
        compose.onNodeWithText("Set up a model to start").assertDoesNotExist()
        compose.onNodeWithText("Open provider settings").assertDoesNotExist()
        assertNull(viewModel.error)

        api.onListProviders = listed
        compose.onNodeWithText("Retry").performClick()

        compose.onNodeWithText("gpt-4o").assertIsDisplayed()
        compose.onNodeWithText(unreachable).assertDoesNotExist()
        compose.onNodeWithText("Retry").assertDoesNotExist()
    }

    @Test
    fun aFirstMessageCanBeStoppedWhileItsSessionIsCreated() {
        api.onCreateSession = { _, _ -> awaitCancellation() }
        showStage()
        send("Hello")

        compose.onNodeWithContentDescription("Stop").assertIsEnabled().performClick()

        compose.onNode(hasSetTextAction() and hasText("Hello")).assertIsDisplayed()
        compose.onNodeWithContentDescription("Send").assertIsEnabled()
    }

    @Test
    fun aMessageThatCannotBeSentReturnsToTheComposerAndShowsWhy() {
        api.onSendInput = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = showStage()

        send("Hello")

        waitForText(unreachable)
        compose.onNode(hasSetTextAction() and hasText("Hello")).assertIsDisplayed()
        assertEquals(emptyList(), viewModel.openSession?.turns)
    }

    @Test
    fun aSessionThatCannotLoadShowsWhyAndLoadsAgainOnRetry() {
        api.onListMessages = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = showStage()
        compose.runOnIdle { viewModel.selectSession(sampleSession("trip", "Trip")) }
        compose.onNodeWithText(unreachable).assertIsDisplayed()
        compose.onNode(hasSetTextAction()).assertDoesNotExist()

        api.onListMessages = { sampleMessageTree(listOf(userMessage("q1", "Recovered"))) }
        compose.onNodeWithText("Retry").performClick()

        waitForText("Recovered")
        compose.onNodeWithText(unreachable).assertDoesNotExist()
        compose.onNode(hasSetTextAction()).assertIsEnabled()
    }

    @Test
    fun aSessionThatLoadsTakesNoTextAndOffersNoTakeover() {
        val loading = CompletableDeferred<ListMessagesReply>()
        api.onListMessages = { loading.await() }
        val viewModel = showStage()
        compose.onNode(hasSetTextAction()).assertIsEnabled()
        compose.runOnIdle { viewModel.selectSession(sampleSession("trip", "Trip")) }

        compose.onNode(hasSetTextAction()).assertDoesNotExist()
        compose.onNodeWithContentDescription("Send").assertIsNotEnabled()
        compose.onNodeWithText("Take over").assertDoesNotExist()
        loading.complete(
            sampleMessageTree(listOf(userMessage("q1", "Hi")), control = SessionControl.ELSEWHERE)
        )

        waitForText("Take over")
    }

    @Test
    fun aFailedTurnOffersItsActionsUntilItIsRetried() {
        val failed = reply("a1", "q1").copy(status = MessageStatus.ERROR, failure = providerFailure)
        val frames =
            ArrayDeque(
                listOf(
                    sampleTurnFrame(
                        askOf("q1", text = "Hello"),
                        failed,
                        end = SessionEventKind.TurnError(providerFailure),
                    ),
                    sampleTurnFrame(askOf("q2", text = "Hello"), reply("a2", "q2", "Hi")),
                )
            )
        api.onWatchSession = { _, _, _ -> flowOf(frames.removeFirst()) }
        showStage()

        send("Hello")
        compose.onAllNodesWithText(PROVIDER_FAILURE_TEXT).assertCountEquals(1)
        compose.onNodeWithText("Retry with gpt-4o").performClick()

        compose.onNodeWithText("Hi").assertIsDisplayed()
        compose.onNodeWithText("Retry with gpt-4o").assertDoesNotExist()
        compose.onAllNodesWithText(PROVIDER_FAILURE_TEXT).assertCountEquals(0)
        val req = lastSendRequest()
        assertEquals("session-1", req.sessionId)
        assertEquals("Hello", req.content)
        assertEquals(OPENAI_ENDPOINT, req.endpointId)
        assertEquals("gpt-4o", req.model)
        assertEquals(InputDelivery.START, req.delivery)
        assertTrue(req.branch == BranchTarget.Root)
    }

    @Test
    fun aKeyFailureOpensItsEndpointAndOffersNoRetry() {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    userMessage("q1", "q1"),
                    reply("a1", "q1").copy(status = MessageStatus.ERROR, failure = keyFailure),
                ),
                leafId = "a1",
            )
        }
        val viewModel = showStage()
        openSession(viewModel)

        compose.onAllNodesWithText(API_KEY_TEXT).assertCountEquals(1)
        compose.onNodeWithText("Retry with gpt-4o").assertDoesNotExist()
        compose.onNodeWithText("Open provider settings").performClick()

        assertEquals(listOf(OPENAI_ENDPOINT), openedEndpoints)
    }

    @Test
    fun aKeyFailureOfADeletedProviderOpensTheProviderList() {
        api.onListProviders = { listOf(sampleProvider("relay", "gpt-4o")) }
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    userMessage("q1", "q1"),
                    reply("a1", "q1").copy(status = MessageStatus.ERROR, failure = keyFailure),
                ),
                leafId = "a1",
            )
        }
        openSession(showStage())

        compose.onNodeWithText("Open provider settings").performClick()

        assertEquals(emptyList(), openedEndpoints)
        assertEquals(1, providerRequests)
    }

    @Test
    fun everyFailedReplyShowsItsFailureAndOnlyTheLastOneOffersActions() {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    userMessage("q1", "q1"),
                    reply("a1", "q1").copy(status = MessageStatus.ERROR, failure = interrupted),
                    userMessage("q2", "Next", "a1"),
                    reply("a2", "q2").copy(status = MessageStatus.ERROR, failure = providerFailure),
                ),
                leafId = "a2",
            )
        }
        val viewModel = showStage()
        openSession(viewModel)

        compose.onNodeWithText(INTERRUPTED_TEXT).performScrollTo().assertIsDisplayed()
        compose.onNodeWithText(PROVIDER_FAILURE_TEXT).assertIsDisplayed()
        compose.onAllNodesWithContentDescription("Copy details").assertCountEquals(2)
        compose.onNodeWithText("Retry with gpt-4o").assertIsDisplayed()
        compose.onNodeWithText("Switch model").assertIsDisplayed()
    }

    @Test
    fun aFailedReplyExpandsItsDetailAndCollapsesItAgain() {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    userMessage("q1", "Hello"),
                    reply("a1", "q1").copy(status = MessageStatus.ERROR, failure = interrupted),
                )
            )
        }
        openSession(showStage())

        compose.onNodeWithContentDescription("Show details").performClick()
        compose.onNodeWithText("upstream closed").assertIsDisplayed()
        compose.onNodeWithContentDescription("Hide details").performClick()
        compose.onNodeWithText("upstream closed").assertDoesNotExist()
    }

    @Test
    fun aFailedReplyKeepsItsPartialTextBesideItsFailureLine() {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    userMessage("q1", "Hello"),
                    reply("a1", "q1", "Partial answer")
                        .copy(status = MessageStatus.ERROR, failure = interrupted),
                ),
                leafId = "a1",
            )
        }
        val viewModel = showStage()
        openSession(viewModel)

        compose.onNodeWithText("Partial answer").assertIsDisplayed()
        compose.onNodeWithText(INTERRUPTED_TEXT).assertIsDisplayed()
    }

    @Test
    fun aContentFilteredReplySaysSo() {
        val filtered = reply("a1", "q1", "Half").copy(contentFiltered = true)
        api.onWatchSession = { _, _, _ ->
            flowOf(sampleTurnFrame(askOf("q1", text = "Hello"), filtered))
        }
        showStage()

        send("Hello")

        compose.onNodeWithText(CONTENT_FILTERED_TEXT).assertIsDisplayed()
        compose.onNodeWithText("Half").assertIsDisplayed()
    }

    @Test
    fun theDockSwitchesTheModelToRetryWithAndANewTurnClosesIt() {
        api.onListProviders = { listOf(sampleProvider("openai", "gpt-4o", "gpt-4o-mini")) }
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "Hello"),
                    sampleMessageSettled(2, askOf("q1", text = "Hello")),
                    sampleTurnError(3, providerFailure),
                )
            )
        }
        showStage()

        send("Hello")
        compose.onNodeWithText("Switch model").performClick()
        compose.onNodeWithText("gpt-4o-mini").performClick()
        compose.onNodeWithText("Retry with gpt-4o-mini").assertIsDisplayed()

        api.onWatchSession = { _, _, _ -> flowOf(sampleTurnFrame(askOf("q2", "q1", "Next"))) }
        send("Next")

        compose.onNodeWithText("Retry with gpt-4o-mini").assertDoesNotExist()
        val req = lastSendRequest()
        assertEquals("Next", req.content)
        assertEquals("gpt-4o-mini", req.model)
        assertEquals(BranchTarget.ActiveLeaf, req.branch)
    }

    @Test
    fun aRunningTurnSupportsFollowUpSteerQueuedCountAndStopping() {
        val frames = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showStage()

        send("Hello")
        compose.onNodeWithText("Thinking…").assertIsDisplayed()
        compose.onNodeWithContentDescription("Stop").assertIsEnabled()
        compose.onNodeWithContentDescription("Follow up").assertDoesNotExist()
        compose.onNodeWithText("Steer").assertDoesNotExist()

        compose.onNode(hasSetTextAction()).performTextInput("More")
        compose.onNodeWithText("Steer").assertIsDisplayed()
        compose.onNodeWithContentDescription("Stop").assertDoesNotExist()
        compose.onNodeWithText("Stop").assertIsDisplayed()
        compose.onNodeWithContentDescription("Follow up").performClick()
        waitForDelivery(InputDelivery.FOLLOW_UP)
        compose.onNodeWithText("Steer").assertDoesNotExist()

        compose.onNode(hasSetTextAction()).performTextInput("Pivot")
        compose.onNodeWithText("Steer").performClick()
        waitForDelivery(InputDelivery.STEER)

        val started = elapsedSeconds()
        compose.mainClock.advanceTimeBy(2_000)
        assertTrue(elapsedSeconds() - started in 1.7..2.0)

        val queued =
            listOf(
                queuedSample("q2", "Pivot", InputDelivery.STEER),
                queuedSample("q3", "More", InputDelivery.FOLLOW_UP),
            )
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Hello"),
                sampleMessageSettled(2, askOf("q1", text = "Hello")),
                sampleMessageSettled(3, stepOf("a1", "q1", callOf("c1", "shell", "{}"))),
                sampleToolCallStarted(4, 0, "c1", "shell", "{}"),
                sampleQueueUpdated(5, queued),
            )
        )
        compose.onNodeWithText("Running shell…").assertIsDisplayed()
        compose.onNodeWithText("2 queued").assertIsDisplayed()

        compose.onNodeWithContentDescription("Stop").performClick()
        compose.waitUntil { api.calls.any { it.name == "abortSession" } }
        assertEquals(Call("abortSession", "session-1"), api.calls.last())

        frames.trySend(
            sampleWatchFrame(
                sampleMessageSettled(6, toolOutput("t1", "a1", "c1", "")),
                sampleMessageSettled(7, reply("a2", "t1").copy(status = MessageStatus.ABORTED)),
                sampleQueueUpdated(8, emptyList()),
                sampleTurnAborted(9),
            )
        )
        frames.close()
        compose.onNodeWithText("Generation stopped").assertIsDisplayed()
        compose.onNodeWithContentDescription("Stop").assertDoesNotExist()
        compose.onNodeWithContentDescription("Send").assertIsNotEnabled()
        compose.onNodeWithText("2 queued").assertDoesNotExist()
    }

    @Test
    fun aTypedDraftKeepsTheRunningTurnStoppable() {
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = showStage()
        send("Hello")

        compose.onNode(hasSetTextAction()).performTextInput("Draft")
        compose.onNodeWithText("Stop").performClick()

        compose.waitUntil { api.calls.any { it.name == "abortSession" } }
        assertEquals("Draft", viewModel.input)
    }

    private fun waitForDelivery(delivery: InputDelivery) {
        compose.waitUntil {
            api.calls.any {
                it.name == "sendInput" &&
                    (it.args.single() as SendInputRequest).delivery == delivery
            }
        }
    }

    private fun queuedSample(id: String, text: String, delivery: InputDelivery): QueuedInput =
        QueuedInput(
            messageId = id,
            content = text,
            endpointId = OPENAI_ENDPOINT,
            model = "gpt-4o",
            delivery =
                if (delivery == InputDelivery.STEER) QueueDelivery.STEER
                else QueueDelivery.FOLLOW_UP,
        )

    @Test
    fun aBrokenStreamShowsAReconnectHintUntilItResumes() {
        val resumed = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, afterSeq, _ ->
            if (afterSeq == 0L) {
                flow {
                    emit(
                        sampleWatchFrame(
                            sampleTurnStarted(1, "q1", content = "Hello"),
                            sampleMessageSettled(2, askOf("q1", text = "Hello")),
                            sampleStepStarted(3, "a1", "q1"),
                            sampleTextDelta(4, 0, "Hi"),
                        )
                    )
                    throw ServiceException(engineDisconnectedFailure())
                }
            } else {
                resumed.consumeAsFlow()
            }
        }
        showStage()
        val hint = "Reconnecting…"

        send("Hello")
        compose.onAllNodesWithText(hint).assertCountEquals(2)
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(600))
        resumed.trySend(sampleWatchFrame(sampleTextDelta(5, 0, " there")))

        compose.waitUntil { compose.onAllNodesWithText(hint).fetchSemanticsNodes().isEmpty() }
        compose.onNodeWithText("Hi there").assertIsDisplayed()
    }

    @Test
    fun aFollowedTurnCountsItsTimeFromWhenTheServiceRecordedItsQuestion() {
        val asked = Clock.System.now().toEpochMilliseconds() - 90_000
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    userMessage("q1", "q1").copy(createdAt = asked),
                    reply("a1", "q1"),
                ),
                leafId = "a1",
                activeMessageId = "q1",
            )
        }
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        val viewModel = showStage()

        compose.runOnIdle { viewModel.selectSession(sampleSession("trip", "Trip")) }

        compose
            .onNode(
                SemanticsMatcher("counts from the question") { node ->
                    node.config
                        .getOrElse(SemanticsProperties.Text) { emptyList() }
                        .any { it.text.matches(Regex("""1m 3\ds""")) }
                }
            )
            .assertIsDisplayed()
    }

    @Test
    fun theModelPickerSwitchesModelsAndLeadsToTheProviders() {
        api.onListProviders = {
            listOf(
                sampleProvider("openai", "gpt-4o", "gpt-4o-mini"),
                sampleProvider("off", "m1", enabled = false),
            )
        }
        showStage()

        compose.onNodeWithText("gpt-4o").performClick()
        compose.onNodeWithText("m1").assertDoesNotExist()
        compose.onNodeWithText("gpt-4o-mini").performClick()
        compose.onNodeWithText("Manage providers").assertDoesNotExist()
        compose.onNodeWithText("gpt-4o-mini").performClick()
        compose.onNodeWithText("Manage providers").performClick()

        compose.onNodeWithText("Manage providers").assertDoesNotExist()
        assertEquals(1, providerRequests)
    }

    private fun inSheet(text: String) = compose.onNode(hasText(text) and hasAnyAncestor(isDialog()))

    private fun ofComposer(text: String) =
        compose.onNode(hasText(text) and !hasAnyAncestor(isDialog()))

    @Test
    fun theModelPickerListsEveryEndpointThatOffersAModel() {
        val relay =
            sampleProvider("relay", name = "Relay")
                .copy(
                    endpoints =
                        listOf(
                            sampleEndpoint(
                                "relay",
                                "gpt-4o",
                                apiFormat = ApiFormat.OPEN_AI_RESPONSES,
                            ),
                            sampleEndpoint("relay", "gpt-4o"),
                            sampleEndpoint(
                                "relay",
                                "claude",
                                apiFormat = ApiFormat.ANTHROPIC_MESSAGES,
                                enabled = false,
                            ),
                        )
                )
        val idle =
            sampleProvider("idle", "o3").withEndpoints {
                copy(models = models.map { it.copy(enabled = false) })
            }
        api.onListProviders = { listOf(relay, idle, sampleProvider("bare")) }
        val viewModel = showStage()

        ofComposer("gpt-4o").performClick()
        compose
            .onAllNodes(hasText("Relay") and hasAnyAncestor(isDialog()))
            .assertCountEquals(2)[0]
            .assertIsDisplayed()
        val provider =
            compose.onAllNodes(hasText("Relay") and hasAnyAncestor(isDialog()))[0].getBoundsInRoot()
        val format = inSheet("Responses").assertIsDisplayed().getBoundsInRoot()
        assertTrue(provider.right <= format.left)
        assertEquals(provider.top, format.top)
        inSheet("Chat Completions").assertIsDisplayed()
        for (absent in listOf("claude", "Anthropic", "idle", "o3", "bare")) {
            compose.onNodeWithText(absent).assertDoesNotExist()
        }
        compose
            .onAllNodes(hasText("gpt-4o") and hasAnyAncestor(isDialog()) and isSelectable())[1]
            .performClick()

        compose.runOnIdle {
            assertEquals(
                ModelChoice("relay:openai-chat-completions", "gpt-4o"),
                viewModel.selection,
            )
        }
    }

    @Test
    fun aModelIsNamedWithItsIdOnlyInThePicker() {
        api.onListProviders = {
            listOf(
                sampleProvider("openai", "gpt-4o").withEndpoints {
                    copy(models = models.map { it.copy(name = "Omni") })
                }
            )
        }
        showStage()
        compose.onNodeWithText("gpt-4o").assertDoesNotExist()
        compose.onNodeWithText("Chat Completions").assertDoesNotExist()

        ofComposer("Omni").performClick()

        compose
            .onNode(hasText("Omni") and hasText("gpt-4o") and isSelectable())
            .assertIsDisplayed()
            .assertIsSelected()
    }

    @Test
    fun thePickerSaysThatNoModelIsEnabled() {
        compose.setContent {
            LemmaTheme {
                ModelPickerSheet(
                    providers = listOf(sampleProvider("bare")),
                    selection = null,
                    pillParams = emptyList(),
                    onParamChange = { _, _ -> },
                    onSelect = {},
                    onManageProviders = { providerRequests++ },
                    onDismiss = {},
                )
            }
        }

        compose.onNodeWithText("No enabled models").assertIsDisplayed()
        compose.onNodeWithText("bare").assertDoesNotExist()
        compose.onNodeWithText("Manage providers").performClick()
        assertEquals(1, providerRequests)
    }

    @Test
    fun withoutAModelTheComposerLeadsToTheProviderSettings() {
        val disabledModel = sampleProvider("openai", "gpt-4o")
        val providers =
            listOf(
                sampleProvider("off", "m1", enabled = false),
                disabledModel.withEndpoints {
                    copy(models = models.map { it.copy(enabled = false) })
                },
            )
        val listed = CompletableDeferred<Unit>()
        api.onListProviders = {
            listed.await()
            providers
        }
        showStage()
        compose.onNodeWithText("Type a message…").assertIsDisplayed()
        compose.onNodeWithText("Open provider settings").assertDoesNotExist()

        listed.complete(Unit)
        compose.onNodeWithText("Set up a model to start").assertIsDisplayed()
        compose.onNodeWithText("Select model").assertDoesNotExist()
        compose.onNodeWithText("Open provider settings").performClick()

        assertEquals(1, providerRequests)
    }

    @Test
    fun theRunningStatusTurnsFromThinkingToReplyingOnceReplyTextStreams() {
        val frames = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showStage()

        send("Plan a trip")
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Plan a trip"),
                sampleMessageSettled(2, askOf("q1", text = "Plan a trip")),
                sampleStepStarted(3, "a1", "q1"),
            )
        )
        compose.onNodeWithText("Thinking…").assertIsDisplayed()
        compose.onNodeWithText("Replying…").assertDoesNotExist()

        frames.trySend(sampleWatchFrame(sampleTextDelta(4, 0, "Pack light")))
        compose.onNodeWithText("Replying…").assertIsDisplayed()
        compose.onNodeWithText("Thinking…").assertDoesNotExist()
    }

    @Test
    fun aThinkingStepCountsItsTimeInTheTimeline() {
        val frames = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showStage()
        val start = System.currentTimeMillis()

        send("Plan a trip")
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Plan a trip"),
                sampleMessageSettled(2, askOf("q1", text = "Plan a trip")),
                sampleStepStarted(3, "a1", "q1"),
                sampleThinkingDelta(4, 0, "Check the weather", at = start),
            )
        )
        compose.onAllNodesWithText("Thinking…")[0].performClick()
        frames.trySend(sampleWatchFrame(sampleThinkingDelta(5, 0, " first", at = start + 500)))
        waitForText("Check the weather first")

        frames.trySend(sampleWatchFrame(sampleTextDelta(6, 1, "Pack light", at = start + 1_500)))
        compose.onNodeWithText("Thought 1.5s").assertIsDisplayed()
        val thinking = thinkingOf("Check the weather first", start, start + 1_500)
        val settled = stepOf("a1", "q1", thinking, textOf("Pack light"))
        frames.trySend(sampleWatchFrame(sampleMessageSettled(7, settled), sampleTurnDone(8)))
        compose.onNodeWithText("Pack light").assertIsDisplayed()
        compose.onNodeWithText("Check the weather first").performClick()
        compose.onNodeWithText("Step details").assertIsDisplayed()
    }

    @Test
    fun toolStepsShowFailuresLiveStreamingResultsAndLongArgumentsInTheirDetails() {
        val frames = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showStage()
        val start = System.currentTimeMillis() - 5_000
        val arguments = (1..40).joinToString(",", "{", "}") { "\"key$it\":$it" }
        val failedShell =
            sampleToolMessage("t1", "a1", "c1", content = "denied") {
                copy(
                    toolName = "shell",
                    isError = true,
                    startedAt = start,
                    finishedAt = start + 1_200,
                )
            }
        val fixedRead =
            sampleToolMessage("t2", "t1", "c2", content = "ok") {
                copy(toolName = "read", startedAt = start + 1_300, finishedAt = start + 2_000)
            }

        send("Read the files")
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Read the files"),
                sampleMessageSettled(2, askOf("q1", text = "Read the files")),
                sampleMessageSettled(
                    3,
                    stepOf("a1", "q1", callOf("c1", "shell", ""), callOf("c2", "read", arguments)),
                ),
                sampleToolCallStarted(3, 0, "c1", "shell", "").at(start),
                sampleMessageSettled(4, failedShell, at = start + 1_200),
                sampleToolCallStarted(5, 1, "c2", "read", arguments).at(start + 1_300),
            )
        )
        compose.onNodeWithText("Ran shell · read").performClick()
        compose.onNodeWithText("Failed").performClick()
        compose.onNodeWithText("denied").assertIsDisplayed()

        Espresso.pressBack()
        compose.onNodeWithText(arguments).performClick()
        compose.onNodeWithText("Waiting for result…").assertIsDisplayed()
        compose.onAllNodesWithText(arguments).assertCountEquals(2)

        frames.trySend(
            sampleWatchFrame(sampleToolCallUpdated(6, "c2", "streaming line 1", at = start + 1_500))
        )
        waitForText("streaming line 1")
        compose.onNodeWithText("streaming line 1").assertIsDisplayed()

        Espresso.pressBack()
        frames.trySend(
            sampleWatchFrame(
                sampleMessageSettled(7, fixedRead, at = start + 2_000),
                sampleTurnDone(8, at = start + 2_100),
            )
        )
        compose.onNodeWithText("Failed · Fixed later").assertExists()
    }

    @Test
    fun fileAndWebStepsShowHighlightedCodeAndOpenableResults() {
        val results =
            """{"provider":"exa","note":"Top hits","results":[""" +
                """{"title":"Rust","url":"https://rust-lang.org","snippet":"Systems language"}]}"""
        val pathArgs = """{"path":"src/main.rs"}"""
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleTurnFrame(
                    askOf("q1", text = "Which language?"),
                    stepOf(
                        "a1",
                        "q1",
                        callOf("c1", "read_file", pathArgs),
                        callOf("c2", "web_search", """{"query":"rust"}"""),
                    ),
                    toolOutput("t1", "a1", "c1", "fn main() {}", details = pathArgs),
                    toolOutput("t2", "t1", "c2", "Top hits", details = results),
                    reply("a2", "t2", "Rust it is"),
                )
            )
        }
        showStage()

        send("Which language?")
        compose.onNodeWithText("Read main.rs · Searched the web").performClick()
        compose.onNodeWithText("exa").assertIsDisplayed()
        compose.onNodeWithText("src/main.rs").performClick()
        compose.onNodeWithText("fn main() {}").assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy code").assertIsDisplayed()

        Espresso.pressBack()
        compose.onNodeWithText("rust").performClick()
        compose.onNodeWithText("Top hits").assertIsDisplayed()
        compose.onNodeWithText("Systems language").assertIsDisplayed()
        compose.onNodeWithText("Rust").performClick()
        val opened = shadowOf(RuntimeEnvironment.getApplication()).nextStartedActivity
        assertEquals("https://rust-lang.org", opened.data.toString())
    }

    @Test
    fun aWebStepWithoutANoteStillShowsItsHits() {
        val hit = WebSearchSource("Kotlin", "https://kotlinlang.org", "")
        compose.setContent {
            LemmaTheme {
                StepDetailSheet(
                    step = stepViewOf(StepLabel.Search, "kotlin"),
                    detail = StepDetail.Web(WebDetail(note = null, sources = listOf(hit))),
                    onDismiss = {},
                )
            }
        }
        compose.onNodeWithText("Kotlin").assertIsDisplayed()
    }

    @Test
    fun aReplyOfUnnamedToolsSummarizesItsStepCount() {
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleTurnFrame(
                    askOf("q1", text = "Go"),
                    stepOf("a1", "q1", callOf("c1", "", "{}")),
                    toolOutput("t1", "a1", "c1", "ok"),
                )
            )
        }
        showStage()

        send("Go")
        compose
            .onNodeWithText("1 step")
            .assert(
                SemanticsMatcher.expectValue(
                    SemanticsProperties.Text,
                    listOf(AnnotatedString("1 step"), AnnotatedString("1 step")),
                )
            )
    }

    private fun forkedTree(running: Boolean = false): ListMessagesReply =
        sampleMessageTree(
            listOf(
                userMessage("q1", "Trip plan"),
                reply("a1", "q1", "Two routes"),
                userMessage("q2", "Coast road?", parentId = "a1"),
                reply("a2", "q2", "Scenic").copy(label = "Keep"),
                userMessage("q3", "Mountain pass?", parentId = "a1"),
                reply("a3", "q3", "Faster"),
            ),
            leafId = "a3",
            activeMessageId = if (running) "q3" else null,
        )

    private fun showForkedSession(tree: ListMessagesReply = forkedTree()): AgentViewModel {
        api.onListMessages = { tree }
        val viewModel = showStage()
        compose.onNodeWithText("Session tree").assertDoesNotExist()
        openSession(viewModel)
        return viewModel
    }

    private fun openTree() {
        compose.onNodeWithText("Session tree").performClick()
        waitForText("Tree · 2 paths")
    }

    private fun searchField() =
        compose.onNode(hasSetTextAction() and hasAnySibling(hasText("Search tree…")))

    private fun scrollTreeTo(text: String) {
        compose
            .onNode(hasScrollToNodeAction() and hasAnyDescendant(hasLongClickAction()))
            .performScrollToNode(hasText(text))
    }

    private fun hasLongClickAction() = SemanticsMatcher.keyIsDefined(SemanticsActions.OnLongClick)

    @Test
    @Config(qualifiers = TALL_SCREEN)
    fun theTreeSheetFiltersAndSearchesItsRows() {
        showForkedSession()

        openTree()
        val hint = "Tap a question to branch · Tap a reply to switch paths · Long-press to label"
        compose.onNodeWithText(hint).assertIsDisplayed()
        compose.onNodeWithText("Coast road?").assertIsDisplayed()
        compose.onNodeWithText("Keep").assertIsDisplayed()

        compose.onNodeWithText("Questions").performClick()
        compose.onNodeWithText("Coast road?").assertIsDisplayed()
        compose.onNodeWithText("Scenic").assertDoesNotExist()

        compose.onNodeWithText("Labeled").performClick()
        compose.onNodeWithText("Coast road?").assertDoesNotExist()
        compose.onNodeWithText("Scenic").assertIsDisplayed()

        compose.onNodeWithText("All").performClick()
        searchField().performTextInput("scenic")
        compose.onNodeWithText("Coast road?").assertDoesNotExist()
        compose.onNodeWithText("Scenic").assertIsDisplayed()

        compose.onNode(hasSetTextAction() and hasText("scenic")).performTextInput("zzz")
        compose.onNodeWithText("No matching messages").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = TALL_SCREEN)
    fun tappingAReplyRowShowsItsPathAndClosesTheTree() {
        showForkedSession()

        openTree()
        compose.onNodeWithText("Scenic").performClick()

        waitForText("Coast road?")
        compose.onNodeWithText("Tree · 2 paths").assertDoesNotExist()
        compose.onNodeWithText("Mountain pass?").assertDoesNotExist()
        assertEquals(Call("setSessionLeaf", "trip", "a2"), api.calls.last())
    }

    @Test
    @Config(qualifiers = TALL_SCREEN)
    fun tappingAQuestionRowRewindsUntilTheBannerRestoresThePathAndDraft() {
        val viewModel = showForkedSession()
        compose.onNode(hasSetTextAction()).performTextInput("my note")

        openTree()
        compose.onNodeWithText("Coast road?").performClick()

        compose.onNodeWithText("Tree · 2 paths").assertDoesNotExist()
        val banner = "Sending starts a new branch. The original is kept."
        compose.onNodeWithText(banner).assertIsDisplayed()
        compose.onNodeWithText("Mountain pass?").assertDoesNotExist()
        assertEquals("Coast road?", viewModel.input)

        compose.onNodeWithText("Restore branch").performClick()
        compose.onNodeWithText(banner).assertDoesNotExist()
        compose.onNodeWithText("Mountain pass?").assertIsDisplayed()
        assertEquals("my note", viewModel.input)
        assertTrue(api.calls.none { it.name == "setSessionLeaf" })
    }

    @Test
    fun aLongPressEditsTheRowLabel() {
        showForkedSession()

        openTree()
        scrollTreeTo("Coast road?")
        compose.onNodeWithText("Coast road?").performTouchInput { longClick() }
        compose.onNodeWithText("Add label").assertIsDisplayed()
        compose
            .onNode(hasSetTextAction() and hasAnySibling(hasText("Label")))
            .performTextInput("Plan B")
        compose.onNodeWithText("Save").performClick()

        compose.onNodeWithText("Plan B").assertIsDisplayed()
        assertEquals(Call("setMessageLabel", "trip", "q2", "Plan B"), api.calls.last())

        compose.onNodeWithText("Plan B").performTouchInput { longClick() }
        compose.onNodeWithText("Edit label").assertIsDisplayed()
        compose.onNode(hasSetTextAction() and hasText("Plan B")).performTextClearance()
        compose.onNodeWithText("Save").performClick()

        compose.onNodeWithText("Plan B").assertDoesNotExist()
        assertEquals(Call("setMessageLabel", "trip", "q2", ""), api.calls.last())

        scrollTreeTo("Scenic")
        compose.onNodeWithText("Scenic").performTouchInput { longClick() }
        compose.onNodeWithText("Edit label").assertIsDisplayed()
        compose.onNodeWithText("Cancel").performClick()
        compose.onNodeWithText("Edit label").assertDoesNotExist()
        compose.onNodeWithText("Keep").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = TALL_SCREEN)
    fun aLabelWrittenBeforeAnotherClientTookOverIsRefusedWithItsReason() {
        val viewModel = showForkedSession()
        openTree()
        scrollTreeTo("Coast road?")
        compose.onNodeWithText("Coast road?").performTouchInput { longClick() }
        compose
            .onNode(hasSetTextAction() and hasAnySibling(hasText("Label")))
            .performTextInput("Plan B")

        val row = sampleSession("trip", "Trip")
        compose.runOnIdle {
            viewModel.followListed(
                listOf(row.copy(leafId = "a3", control = SessionControl.ELSEWHERE))
            )
        }
        compose.onNodeWithText("Save").performClick()

        waitForText("Another window controls this session. Take over to make changes.")
        assertTrue(api.calls.none { it.name == "setMessageLabel" })
    }

    @Test
    @Config(qualifiers = TALL_SCREEN)
    fun whileALeafSwitchIsOnItsWayTheTreeAndTheRepliesTakeNoEdits() {
        val switching = CompletableDeferred<Unit>()
        api.onSetSessionLeaf = { _, _ -> switching.await() }
        val viewModel = showForkedSession()
        openTree()
        compose.onNodeWithText("Scenic").performClick()
        compose.waitUntil { !viewModel.canEditSession }

        openTree()
        compose.onNodeWithText("Coast road?").performClick()

        compose.onNodeWithText("Tree · 2 paths").assertIsDisplayed()
        compose.onNodeWithText("Restore branch").assertDoesNotExist()
        switching.complete(Unit)
        compose.waitUntil { viewModel.canEditSession }
    }

    @Test
    @Config(qualifiers = TALL_SCREEN)
    fun whileATurnRunsTappingRowsLeavesThePathAlone() {
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        showForkedSession(forkedTree(running = true))

        openTree()
        compose.onNodeWithText("Coast road?").performClick()
        compose.onNodeWithText("Scenic").performClick()

        compose.onNodeWithText("Tree · 2 paths").assertIsDisplayed()
        compose.onNodeWithText("Restore branch").assertDoesNotExist()
        assertTrue(api.calls.none { it.name == "setSessionLeaf" })
    }

    @Test
    @Config(qualifiers = TALL_SCREEN)
    fun anObservedSessionShowsTheDraftOfItsWriterUntilATapTakesOver() {
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        api.onListMessages = {
            forkedTree(running = true)
                .copy(control = SessionControl.ELSEWHERE, draft = "typed elsewhere")
        }
        val taking = CompletableDeferred<Session>()
        api.onTakeControl = { taking.await() }
        val viewModel = showStage()
        openSession(viewModel)

        waitForText("typed elsewhere")
        compose.onNode(hasSetTextAction()).assertDoesNotExist()
        compose.onNodeWithText("Stop").performClick()
        compose.waitUntil { api.calls.any { it.name == "abortSession" } }

        compose.onNodeWithText("Controlled elsewhere").assertIsDisplayed()
        compose.onNodeWithText("Take over").performClick()
        waitForText("Taking over…")
        compose.onNodeWithText("Controlled elsewhere").assertDoesNotExist()
        taking.complete(sampleSession("trip", "Trip").copy(draft = "typed elsewhere"))
        compose.waitUntil { viewModel.control == ComposerControl.ACTIVE }

        compose.onNodeWithText("Taking over…").assertDoesNotExist()
        compose.onNode(hasSetTextAction()).assertIsFocused()
        assertEquals(emptyList(), api.draftWrites)
    }
}
