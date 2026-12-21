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
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasAnySibling
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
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
import com.russhwolf.settings.MapSettings
import io.github.mistvesper.gen.lemma.v1.ContentBlock
import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.InputDisposition
import io.github.mistvesper.gen.lemma.v1.ListMessagesResponse
import io.github.mistvesper.gen.lemma.v1.MessageRole as ProtoMessageRole
import io.github.mistvesper.gen.lemma.v1.MessageStatus
import io.github.mistvesper.gen.lemma.v1.SendInputRequest
import io.github.mistvesper.gen.lemma.v1.Unauthenticated
import io.github.mistvesper.gen.lemma.v1.Unavailable
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.gen.lemma.v1.contentBlock
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.queuedInput
import io.github.mistvesper.gen.lemma.v1.sendInputResponse
import io.github.mistvesper.gen.lemma.v1.textBlock
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.at
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.epochTimestamp
import io.github.mistvesper.lemma.client.generalFailure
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
import io.github.mistvesper.lemma.client.sampleTurnStarted
import io.github.mistvesper.lemma.client.sampleWatchFrame
import io.github.mistvesper.lemma.client.unauthenticatedFailure
import io.github.mistvesper.lemma.client.unavailableFailure
import io.github.mistvesper.lemma.client.withText
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.theme.LemmaTheme
import java.time.Duration
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Clock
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
private const val INTERRUPTED_TEXT = "The reply was interrupted, try again"
private const val PROVIDER_FAILURE_TEXT =
    "The provider failed or is overloaded, try again or switch models"
private const val API_KEY_TEXT = "The API key is invalid, update it in the provider settings"
private const val CONTENT_FILTERED_TEXT = "The provider's content policy stopped this reply"

@RunWith(RobolectricTestRunner::class)
class SessionStageTest {

    @get:Rule val compose = createComposeRule()

    private val api =
        FakeLemmaApi().apply {
            onListProviders = { listOf(sampleProvider("openai", "gpt-4o")) }
            onSendInput = { req ->
                sendInputResponse {
                    if (req.delivery == InputDelivery.INPUT_DELIVERY_START) {
                        messageId = "q${calls.count { it.name == "sendInput" }}"
                        disposition = InputDisposition.INPUT_DISPOSITION_STARTED
                    } else {
                        messageId = "queued"
                        disposition = InputDisposition.INPUT_DISPOSITION_QUEUED_FOLLOW_UP
                    }
                }
            }
        }
    private var providerRequests = 0
    private val openedProviders = mutableListOf<String>()
    private val unreachable = "Connection failed, try again"
    private val interrupted =
        unavailableFailure(Unavailable.Reason.REASON_REPLY_INTERRUPTED, "upstream closed")
    private val providerFailure =
        unavailableFailure(Unavailable.Reason.REASON_PROVIDER_FAILURE, "upstream 500")
    private val keyFailure = unauthenticatedFailure(Unauthenticated.Reason.REASON_API_KEY_INVALID)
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
                settings = SettingsRepository(MapSettings()),
                savedState = SavedStateHandle(),
                defaultDispatcher = Dispatchers.Main.immediate,
                commitIntervalMillis = 0L,
            )
        compose.setContent {
            LemmaTheme {
                SessionStage(
                    viewModel = viewModel,
                    sessionTitle = null,
                    createSession = api::createSession,
                    onOpenDrawer = {},
                    onManageProviders = { providerRequests++ },
                    onOpenProvider = { openedProviders += it },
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

    private fun userMessage(
        id: String,
        text: String,
        parentId: String? = null,
        label: String? = null,
    ) =
        sampleMessage(id, ProtoMessageRole.MESSAGE_ROLE_USER, parentId = parentId)
            .withText(text)
            .copy { if (label != null) this.label = label }

    private fun reply(
        id: String,
        parentId: String,
        content: String = "",
        blocks: List<ContentBlock> =
            if (content.isEmpty()) emptyList()
            else listOf(contentBlock { text = textBlock { text = content } }),
    ) =
        sampleMessage(id, ProtoMessageRole.MESSAGE_ROLE_ASSISTANT, "openai", "gpt-4o", parentId)
            .copy {
                this.blocks.clear()
                this.blocks.addAll(blocks)
            }

    private fun toolOutput(
        id: String,
        parentId: String,
        callId: String,
        content: String,
        details: String = "",
    ) =
        sampleToolMessage(id, parentId, callId, content = content) {
            if (details.isNotEmpty()) this.details = details
        }

    @Test
    fun sessionSheetSaverRoundTripsLightweightIdsAndOpenUriSafelySwallowsErrors() {
        val sheets =
            listOf(
                SessionSheet.None,
                SessionSheet.ModelPicker,
                SessionSheet.Tree,
                SessionSheet.Step("step-1"),
                SessionSheet.Code("msg-1", 3),
            )
        for (sheet in sheets) {
            assertEquals(sheet, decodeSessionSheet(encodeSessionSheet(sheet)))
        }
        assertEquals(SessionSheet.None, decodeSessionSheet("code:bad:msg"))
        assertEquals(SessionSheet.None, decodeSessionSheet("code:1:"))
        assertEquals(SessionSheet.None, decodeSessionSheet("unknown"))

        val messages = listOf(stepOf("a1", null, textOf("Intro\n\n```kotlin\nval x = 1\n```")))
        assertEquals(ResolvedCodeBlock("val x = 1", "kotlin"), findCodeBlock(messages, "a1", 1))
        assertNull(findCodeBlock(messages, "a1", 0))
        assertNull(findCodeBlock(messages, "missing", 1))

        val brokenHandler =
            object : UriHandler {
                override fun openUri(uri: String) {
                    throw IllegalArgumentException("bad uri: $uri")
                }
            }
        openUriSafely(brokenHandler, "not-a-uri")
    }

    @Test
    fun aReplyShowsItsThinkingAndToolCallsInOneTimelineWhoseStepsOpenTheirDetails() {
        val toolMsg = toolOutput("t1", "a1", "c1", "Fri")
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "What day is it?"),
                    sampleStepStarted(2, "a1", "q1"),
                    sampleThinkingDelta(3, 0, "Need the date\n\nCheck the clock"),
                    sampleMessageSettled(
                        4,
                        stepOf(
                            "a1",
                            "q1",
                            thinkingOf("Need the date\n\nCheck the clock"),
                            callOf("c1", "bash", """{"cmd":"date"}"""),
                        ),
                    ),
                    sampleToolCallStarted(4, 1, "c1", "bash", """{"cmd":"date"}"""),
                    sampleMessageSettled(5, toolMsg),
                    sampleStepStarted(6, "a2", "t1"),
                    sampleTurnError(7, interrupted),
                )
            )
        }
        showStage()

        send("What day is it?")

        compose.onAllNodesWithText(INTERRUPTED_TEXT).assertCountEquals(1)
        compose.onNodeWithText("Check the clock").assertDoesNotExist()
        compose.onNodeWithText("Thought · ran {\"cmd\":\"date\"}").performClick()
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
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "Hi"),
                    sampleStepStarted(2, "a1", "q1"),
                    sampleTextDelta(3, 0, "Hello there"),
                    sampleTurnDone(4),
                )
            )
        }
        showStage()

        send("Hi")

        compose.onNodeWithText("openai · gpt-4o").assertIsDisplayed()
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
    fun aCodeBlockInAReplyOpensInASheetTitledWithItsLanguage() {
        val answer = "Run:\n\n```kotlin\nval x = 1\n```\n\nThen:\n\n```\nls -la\n```\n\nDone."
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "How?"),
                    sampleStepStarted(2, "a1", "q1"),
                    sampleTextDelta(3, 0, answer),
                    sampleTurnDone(4),
                )
            )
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
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showStage()

        send("Hello")
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Hello"),
                sampleStepStarted(2, "a1", "q1"),
                sampleMessageSettled(3, stepOf("a1", "q1", callOf("c1", "bash", "{}"))),
                sampleToolCallStarted(3, 0, "c1", "bash", "{}"),
            )
        )
        compose.onNodeWithText("ran {}").assertIsDisplayed()

        frames.trySend(
            sampleWatchFrame(
                sampleMessageSettled(4, toolOutput("t1", "a1", "c1", "ok")),
                sampleStepStarted(4, "a2", "t1"),
            )
        )
        compose.onNodeWithText("Thinking").assertIsDisplayed()
        frames.trySend(sampleWatchFrame(sampleTurnAborted(5)))
        compose.onNodeWithText("Generation stopped.").assertIsDisplayed()
    }

    @Test
    fun aFailureOutsideATurnShowsAsASnackbarThatGoesAway() {
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        val viewModel = showStage()

        compose.onNodeWithText(unreachable).assertIsDisplayed()
        compose.onNodeWithText("Retry", substring = true).assertDoesNotExist()
        compose.mainClock.advanceTimeBy(5_000)

        compose.onNodeWithText(unreachable).assertDoesNotExist()
        assertNull(viewModel.error)
    }

    @Test
    fun aFailureWithADetailOffersToCopyItFromTheSnackbar() {
        api.onListProviders = { throw ServiceException(generalFailure("db: closed")) }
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
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        showStage()

        compose.onNodeWithText(unreachable).assertIsDisplayed()
        compose.onNodeWithText("Copy details").assertDoesNotExist()
    }

    @Test
    fun aFailedTurnWithADetailOffersToCopyItBesideTheFailure() {
        api.onSendInput = { throw ServiceException(generalFailure("db: closed")) }
        showStage()

        send("Hello")

        compose.onNodeWithText("Internal error").assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy details").assertIsDisplayed()
    }

    @Test
    fun aFailedTurnOffersItsActionsUntilItIsRetried() {
        api.onSendInput = { _ ->
            if (api.calls.count { it.name == "sendInput" } == 1) {
                throw ServiceException(providerFailure)
            }
            sendInputResponse {
                messageId = "q2"
                disposition = InputDisposition.INPUT_DISPOSITION_STARTED
            }
        }
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q2", content = "Hello"),
                    sampleStepStarted(2, "a2", "q2"),
                    sampleTextDelta(3, 0, "Hi"),
                    sampleTurnDone(4),
                )
            )
        }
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
        assertEquals("openai", req.providerId)
        assertEquals("gpt-4o", req.model)
        assertEquals(InputDelivery.INPUT_DELIVERY_START, req.delivery)
        assertTrue(req.fromRoot)
    }

    @Test
    fun aKeyFailureOpensItsProviderAndOffersNoRetry() {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    userMessage("q1", "q1"),
                    reply("a1", "q1").copy {
                        status = MessageStatus.MESSAGE_STATUS_ERROR
                        failure = keyFailure
                    },
                ),
                leafId = "a1",
            )
        }
        val viewModel = showStage()
        compose.runOnIdle { viewModel.selectSession(sampleSession("trip", "Trip")) }
        compose.waitUntil { viewModel.path.isNotEmpty() }

        compose.onAllNodesWithText(API_KEY_TEXT).assertCountEquals(1)
        compose.onNodeWithText("Retry with gpt-4o").assertDoesNotExist()
        compose.onNodeWithText("Open provider settings").performClick()

        assertEquals(listOf("openai"), openedProviders)
    }

    @Test
    fun everyFailedReplyShowsItsFailureAndOnlyTheLastOneOffersActions() {
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    userMessage("q1", "q1"),
                    reply("a1", "q1").copy {
                        status = MessageStatus.MESSAGE_STATUS_ERROR
                        failure = interrupted
                    },
                    userMessage("q2", "Next", "a1"),
                    reply("a2", "q2").copy {
                        status = MessageStatus.MESSAGE_STATUS_ERROR
                        failure = providerFailure
                    },
                ),
                leafId = "a2",
            )
        }
        val viewModel = showStage()
        compose.runOnIdle { viewModel.selectSession(sampleSession("trip", "Trip")) }
        compose.waitUntil { viewModel.path.isNotEmpty() }

        compose.onNodeWithText(INTERRUPTED_TEXT).performScrollTo().assertIsDisplayed()
        compose.onNodeWithText(PROVIDER_FAILURE_TEXT).assertIsDisplayed()
        compose.onAllNodesWithContentDescription("Copy details").assertCountEquals(2)
        compose.onNodeWithText("Retry with gpt-4o").assertIsDisplayed()
        compose.onNodeWithText("Switch model").assertIsDisplayed()
    }

    @Test
    fun aFailedReplyExpandsItsDetailAndCollapsesItAgain() {
        api.onSendInput = { throw ServiceException(interrupted) }
        showStage()

        send("Hello")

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
                    reply("a1", "q1", "Partial answer").copy {
                        status = MessageStatus.MESSAGE_STATUS_ERROR
                        failure = interrupted
                    },
                ),
                leafId = "a1",
            )
        }
        val viewModel = showStage()
        compose.runOnIdle { viewModel.selectSession(sampleSession("trip", "Trip")) }
        compose.waitUntil { viewModel.path.isNotEmpty() }

        compose.onNodeWithText("Partial answer").assertIsDisplayed()
        compose.onNodeWithText(INTERRUPTED_TEXT).assertIsDisplayed()
    }

    @Test
    fun aContentFilteredReplySaysSo() {
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "Hello"),
                    sampleStepStarted(2, "a1", "q1"),
                    sampleMessageSettled(
                        3,
                        stepOf("a1", "q1", textOf("Half")).copy { contentFiltered = true },
                    ),
                    sampleTurnDone(4),
                )
            )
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
                    sampleTurnError(2, providerFailure),
                )
            )
        }
        showStage()

        send("Hello")
        compose.onNodeWithText("Switch model").performClick()
        compose.onNodeWithText("gpt-4o-mini").performClick()
        compose.onNodeWithText("Retry with gpt-4o-mini").assertIsDisplayed()

        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q2", parentId = "q1", content = "Next") {
                        model = "gpt-4o-mini"
                    },
                    sampleTurnDone(2),
                )
            )
        }
        send("Next")

        compose.onNodeWithText("Retry with gpt-4o-mini").assertDoesNotExist()
        val req = lastSendRequest()
        assertEquals("Next", req.content)
        assertEquals("gpt-4o-mini", req.model)
        assertEquals(SendInputRequest.BranchCase.BRANCH_NOT_SET, req.branchCase)
    }

    @Test
    fun aRunningTurnSupportsFollowUpSteerQueuedCountAndStopping() {
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showStage()

        send("Hello")
        compose.onNodeWithText("Thinking…").assertIsDisplayed()
        compose.onNodeWithContentDescription("Follow up").assertIsNotEnabled()
        compose.onNodeWithText("Steer").assertDoesNotExist()

        compose.onNode(hasSetTextAction()).performTextInput("More")
        compose.onNodeWithText("Steer").assertIsDisplayed()
        compose.onNodeWithContentDescription("Follow up").performClick()
        waitForDelivery(InputDelivery.INPUT_DELIVERY_FOLLOW_UP)
        compose.onNodeWithText("Steer").assertDoesNotExist()

        compose.onNode(hasSetTextAction()).performTextInput("Pivot")
        compose.onNodeWithText("Steer").performClick()
        waitForDelivery(InputDelivery.INPUT_DELIVERY_STEER)

        val started = elapsedSeconds()
        compose.mainClock.advanceTimeBy(2_000)
        assertTrue(elapsedSeconds() - started in 1.7..2.0)

        val queued =
            listOf(
                queuedSample("q2", "Pivot", InputDelivery.INPUT_DELIVERY_STEER),
                queuedSample("q3", "More", InputDelivery.INPUT_DELIVERY_FOLLOW_UP),
            )
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Hello"),
                sampleStepStarted(2, "a1", "q1"),
                sampleMessageSettled(3, stepOf("a1", "q1", callOf("c1", "bash", "{}"))),
                sampleToolCallStarted(3, 0, "c1", "bash", "{}"),
                sampleQueueUpdated(4, queued),
            )
        )
        compose.onNodeWithText("Running bash…").assertIsDisplayed()
        compose.onNodeWithText("2 queued").assertIsDisplayed()

        compose.onNodeWithText("Stop").performClick()
        compose.waitUntil { api.calls.any { it.name == "abortSession" } }
        assertEquals(Call("abortSession", "session-1"), api.calls.last())

        frames.trySend(sampleWatchFrame(sampleTurnAborted(5)))
        frames.close()
        compose.onNodeWithText("Generation stopped.").assertIsDisplayed()
        compose.onNodeWithText("Stop").assertDoesNotExist()
        compose.onNodeWithText("2 queued").assertDoesNotExist()
    }

    private fun waitForDelivery(delivery: InputDelivery) {
        compose.waitUntil {
            api.calls.any {
                it.name == "sendInput" &&
                    (it.args.single() as SendInputRequest).delivery == delivery
            }
        }
    }

    private fun queuedSample(id: String, text: String, delivery: InputDelivery) = queuedInput {
        messageId = id
        content = text
        providerId = "openai"
        model = "gpt-4o"
        this.delivery = delivery
    }

    @Test
    fun aBrokenStreamShowsAReconnectHintUntilItResumes() {
        val resumed = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, afterSeq, _ ->
            if (afterSeq == 0L) {
                flow {
                    emit(
                        sampleWatchFrame(
                            sampleTurnStarted(1, "q1", content = "Hello"),
                            sampleStepStarted(2, "a1", "q1"),
                            sampleTextDelta(3, 0, "Hi"),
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
        resumed.trySend(sampleWatchFrame(sampleTextDelta(4, 0, " there")))

        compose.waitUntil { compose.onAllNodesWithText(hint).fetchSemanticsNodes().isEmpty() }
        compose.onNodeWithText("Hi there").assertIsDisplayed()
    }

    @Test
    fun aFollowedTurnCountsItsTimeFromWhenTheServiceRecordedItsQuestion() {
        val asked = Clock.System.now().toEpochMilliseconds() - 90_000
        api.onListMessages = {
            sampleMessageTree(
                listOf(
                    userMessage("q1", "q1").copy { createdAt = epochTimestamp(asked) },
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

    @Test
    fun aThinkingStepCountsItsTimeInTheTimeline() {
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showStage()
        val start = System.currentTimeMillis()

        send("Plan a trip")
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Plan a trip"),
                sampleStepStarted(2, "a1", "q1"),
                sampleThinkingDelta(3, 0, "Check the weather", at = start),
            )
        )
        compose.onAllNodesWithText("Thinking…")[0].performClick()
        frames.trySend(sampleWatchFrame(sampleThinkingDelta(4, 0, " first", at = start + 500)))
        waitForText("Check the weather first")

        frames.trySend(sampleWatchFrame(sampleTextDelta(5, 1, "Pack light", at = start + 1_500)))
        compose.onNodeWithText("Thought 1.5s").assertIsDisplayed()
        frames.trySend(sampleWatchFrame(sampleTurnDone(6, at = start + 2_000)))
        compose.onNodeWithText("Pack light").assertIsDisplayed()
        compose.onNodeWithText("Check the weather first").performClick()
        compose.onNodeWithText("Step details").assertIsDisplayed()
    }

    @Test
    fun toolStepsShowFailuresLiveStreamingResultsAndLongArgumentsInTheirDetails() {
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showStage()
        val start = System.currentTimeMillis() - 5_000
        val arguments = (1..40).joinToString(",", "{", "}") { "\"key$it\":$it" }
        val failedBash =
            sampleToolMessage("t1", "a1", "c1", content = "denied") {
                toolName = "bash"
                isError = true
                startedAt = epochTimestamp(start)
                finishedAt = epochTimestamp(start + 1_200)
            }
        val fixedRead =
            sampleToolMessage("t2", "t1", "c2", content = "ok") {
                toolName = "read"
                startedAt = epochTimestamp(start + 1_300)
                finishedAt = epochTimestamp(start + 2_000)
            }

        send("Read the files")
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q1", content = "Read the files"),
                sampleStepStarted(2, "a1", "q1"),
                sampleMessageSettled(
                    3,
                    stepOf("a1", "q1", callOf("c1", "bash", ""), callOf("c2", "read", arguments)),
                ),
                sampleToolCallStarted(3, 0, "c1", "bash", "").at(start),
                sampleMessageSettled(4, failedBash, at = start + 1_200),
                sampleToolCallStarted(5, 1, "c2", "read", arguments).at(start + 1_300),
            )
        )
        compose.onNodeWithText("ran bash · read").performClick()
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
        compose.onNodeWithText("Failed · fixed later").assertExists()
    }

    @Test
    fun fileAndWebStepsShowHighlightedCodeAndOpenableResults() {
        val results =
            """{"provider":"exa","note":"Top hits","results":[""" +
                """{"title":"Rust","url":"https://rust-lang.org","snippet":"Systems language"}]}"""
        val pathArgs = """{"path":"src/main.rs"}"""
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "Which language?"),
                    sampleStepStarted(2, "a1", "q1"),
                    sampleMessageSettled(
                        3,
                        stepOf(
                            "a1",
                            "q1",
                            callOf("c1", "read_file", pathArgs),
                            callOf("c2", "web_search", """{"query":"rust"}"""),
                        ),
                    ),
                    sampleToolCallStarted(3, 0, "c1", "read_file", pathArgs),
                    sampleMessageSettled(
                        4,
                        toolOutput("t1", "a1", "c1", "fn main() {}", details = pathArgs),
                    ),
                    sampleToolCallStarted(5, 1, "c2", "web_search", """{"query":"rust"}"""),
                    sampleMessageSettled(
                        6,
                        toolOutput("t2", "t1", "c2", "Top hits", details = results),
                    ),
                    sampleStepStarted(7, "a2", "t2"),
                    sampleTextDelta(8, 0, "Rust it is"),
                    sampleTurnDone(9),
                )
            )
        }
        showStage()

        send("Which language?")
        compose.onNodeWithText("read main.rs · searched the web").performClick()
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
        val noNoteStep =
            TurnStep(
                id = "w-no-note",
                toolName = "web_search",
                argument = "kotlin",
                startedAt = null,
                finishedAt = null,
                running = false,
                detail =
                    StepDetail.Web(
                        note = null,
                        hits = listOf(StepDetail.Web.Hit("Kotlin", "https://kotlinlang.org", "")),
                    ),
            )
        compose.setContent { LemmaTheme { StepDetailSheet(step = noNoteStep, onDismiss = {}) } }
        compose.onNodeWithText("Kotlin").assertIsDisplayed()
    }

    @Test
    fun aReplyOfUnnamedToolsSummarizesItsStepCount() {
        api.onWatchSession = { _, _, _ ->
            flowOf(
                sampleWatchFrame(
                    sampleTurnStarted(1, "q1", content = "Go"),
                    sampleStepStarted(2, "a1", "q1"),
                    sampleMessageSettled(3, stepOf("a1", "q1", callOf("c1", "", "{}"))),
                    sampleToolCallStarted(3, 0, "c1", "", "{}"),
                    sampleMessageSettled(4, toolOutput("t1", "a1", "c1", "ok")),
                    sampleTurnDone(5),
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

    private fun forkedTree(running: Boolean = false): ListMessagesResponse =
        sampleMessageTree(
            listOf(
                userMessage("q1", "Trip plan"),
                reply("a1", "q1", "Two routes"),
                userMessage("q2", "Coast road?", parentId = "a1"),
                reply("a2", "q2", "Scenic").copy { label = "Keep" },
                userMessage("q3", "Mountain pass?", parentId = "a1"),
                reply("a3", "q3", "Faster"),
            ),
            leafId = "a3",
            activeMessageId = if (running) "q3" else null,
        )

    private fun showForkedSession(tree: ListMessagesResponse = forkedTree()): AgentViewModel {
        api.onListMessages = { tree }
        val viewModel = showStage()
        compose.onNodeWithText("Session tree").assertDoesNotExist()
        compose.runOnIdle { viewModel.selectSession(sampleSession("trip", "Trip")) }
        compose.waitUntil { viewModel.path.isNotEmpty() }
        return viewModel
    }

    private fun openTree() {
        compose.onNodeWithText("Session tree").performClick()
        compose.onNodeWithText("Tree · 2 paths").assertIsDisplayed()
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
        val hint = "Tap a question to branch · tap a reply to switch path · long-press to label"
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
        compose.onNodeWithText("No matching messages.").assertIsDisplayed()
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
        val banner = "Rewound before question · sending starts a new branch (original kept)"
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
        compose.onNodeWithText("Label").assertIsDisplayed()
        compose
            .onNode(hasSetTextAction() and hasAnySibling(hasText("Label…")))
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
}
