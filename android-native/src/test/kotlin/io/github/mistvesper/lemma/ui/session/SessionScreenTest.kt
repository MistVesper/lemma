package io.github.mistvesper.lemma.ui.session

import androidx.compose.foundation.layout.Column
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.lifecycle.SavedStateHandle
import androidx.test.espresso.Espresso
import io.github.mistvesper.lemma.BackGesture
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageTree
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.client.sampleSessionListFrame
import io.github.mistvesper.lemma.client.sampleStepStarted
import io.github.mistvesper.lemma.client.sampleTextDelta
import io.github.mistvesper.lemma.client.sampleTurnStarted
import io.github.mistvesper.lemma.client.sampleWatchFrame
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.client.withText
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.Session
import io.github.mistvesper.lemma.core.SessionFrame
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.data.inMemoryPreferences
import io.github.mistvesper.lemma.surface.SessionMarker
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.agent.AgentViewModel
import io.github.mistvesper.lemma.ui.agent.SessionStage
import io.github.mistvesper.lemma.ui.agent.callOf
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.consumeAsFlow
import kotlinx.coroutines.flow.flow
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class SessionScreenTest {

    @get:Rule val compose = createComposeRule()

    private val api =
        FakeLemmaApi().apply {
            onListProviders = { listOf(sampleProvider("openai", "gpt-4o")) }
        }
    private val backGesture = BackGesture(compose)
    private val trip = sampleSession("trip", "Trip", updatedAt = System.currentTimeMillis())

    /** Shows the screen once the engine lists [listed]. */
    private fun showSession(
        vararg listed: Session = arrayOf(trip, sampleSession("old", "Old")),
        onBackAtRoot: () -> Unit = {},
    ) {
        api.sessionFrames.trySend(sampleSessionListFrame(*listed, reset = true))
        val agent =
            AgentViewModel(
                api = api,
                settings = SettingsRepository(inMemoryPreferences()),
                savedState = SavedStateHandle(),
                defaultDispatcher = kotlinx.coroutines.Dispatchers.Main.immediate,
            )
        val sessions = SessionListViewModel(api, agent.asSessionActions())
        compose.setContent {
            backGesture.Source()
            LemmaTheme {
                SessionScreen(
                    sessions = sessions,
                    openSessionId = agent.openSession?.id,
                    onNewSession = agent::newSession,
                    onOpenSettings = {},
                    onBackAtRoot = onBackAtRoot,
                ) { openDrawer ->
                    SessionStage(
                        viewModel = agent,
                        sessionTitle = sessions.currentSession?.title,
                        createSession = sessions::createSession,
                        onOpenDrawer = openDrawer,
                        onManageProviders = {},
                        onOpenEndpoint = {},
                    )
                }
            }
        }
    }

    private fun waitForText(text: String) {
        compose.waitUntil(timeoutMillis = 5_000) {
            compose.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
        }
    }

    @Test
    fun theDrawerGroupsSessionsAndRenamesOrDeletesThem() {
        showSession()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Today").assertIsDisplayed()
        compose.onNodeWithText("Earlier").assertIsDisplayed()

        compose.onAllNodesWithContentDescription("More actions")[0].performClick()
        compose.onNodeWithText("Rename").performClick()
        compose.onNode(hasSetTextAction() and hasText("Trip")).performTextReplacement("Paris")
        compose.onNodeWithText("Save").performClick()
        api.sessionFrames.trySend(sampleSessionListFrame(trip.copy(title = "Paris")))
        compose.onNodeWithText("Paris").assertIsDisplayed()

        compose.onAllNodesWithContentDescription("More actions")[1].performClick()
        compose.onNodeWithText("Delete").performClick()
        compose.onNodeWithText("Delete session?").assertIsDisplayed()
        compose.onAllNodesWithText("Delete")[0].performClick()
        api.sessionFrames.trySend(sampleSessionListFrame(deleted = listOf("old")))
        compose.onNodeWithText("Old").assertDoesNotExist()

        assertEquals(
            listOf(Call("renameSession", "trip", "Paris"), Call("deleteSession", "old")),
            api.calls.filter { it.name == "renameSession" || it.name == "deleteSession" },
        )
    }

    @Test
    fun theDeletionOfASessionThatIsGoneIsNoLongerAskedFor() {
        showSession()
        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onAllNodesWithContentDescription("More actions")[1].performClick()
        compose.onNodeWithText("Delete").performClick()
        compose.onNodeWithText("Delete session?").assertIsDisplayed()

        api.sessionFrames.trySend(sampleSessionListFrame(deleted = listOf("old")))

        compose.onNodeWithText("Delete session?").assertDoesNotExist()
        compose.onNodeWithText("Trip").assertIsDisplayed()
    }

    @Test
    fun aRenameTheEngineRejectsKeepsTheDialogOpenWithTheViolation() {
        api.onRenameSession = { _, _ ->
            throw ServiceException(
                fieldFailure(
                    listOf(
                        violation(
                            Field.SessionTitle,
                            FieldRule.REQUIRED,
                        )
                    )
                )
            )
        }
        showSession()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onAllNodesWithContentDescription("More actions")[0].performClick()
        compose.onNodeWithText("Rename").performClick()
        compose.onNode(hasSetTextAction() and hasText("Trip")).performTextReplacement("")
        compose.onNodeWithText("Save").performClick()

        compose.onNodeWithText("Title is required").assertIsDisplayed()
        compose.onNodeWithText("Rename").assertIsDisplayed()
    }

    @Test
    fun theDrawerShowsLoadingAndRetryOnLoadFailure() {
        val failing = CompletableDeferred<Unit>()
        api.onWatchSessions = {
            flow {
                failing.await()
                throw ServiceException(engineDisconnectedFailure())
            }
        }
        showSession()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).assertExists()
        failing.complete(Unit)
        waitForText("Connection failed. Try again.")

        api.onWatchSessions = { api.sessionFrames.consumeAsFlow() }
        compose.onNodeWithText("Retry").performClick()
        waitForText("Trip")
    }

    @Test
    fun theDrawerSaysWhenThereAreNoSessions() {
        showSession(*emptyArray())

        compose.onNodeWithContentDescription("Show sessions").performClick()

        compose.onNodeWithText("No sessions yet").assertIsDisplayed()
    }

    @Test
    fun theOpenDrawerPushesTheSessionAside() {
        showSession()
        val title = compose.onNodeWithText("Lemma")
        val closed = title.getBoundsInRoot().left

        compose.onNodeWithContentDescription("Show sessions").performClick()
        assertEquals(closed + SESSION_DRAWER_WIDTH, title.getUnclippedBoundsInRoot().left)

        Espresso.pressBack()
        assertEquals(closed, title.getBoundsInRoot().left)
    }

    @Test
    fun backClosesTheOpenDrawer() {
        var backsAtRoot = 0
        showSession(onBackAtRoot = { backsAtRoot++ })

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Today").assertIsDisplayed()
        Espresso.pressBack()
        compose.onNodeWithText("Today").assertIsNotDisplayed()
        compose.onNodeWithText("Type a message…").assertIsDisplayed()
        assertEquals(0, backsAtRoot)
    }

    @Test
    fun aCompletedBackGestureClosesTheDrawer() {
        var backsAtRoot = 0
        showSession(onBackAtRoot = { backsAtRoot++ })
        val title = compose.onNodeWithText("Lemma")
        val closed = title.getBoundsInRoot().left
        compose.onNodeWithContentDescription("Show sessions").performClick()

        backGesture.swipeTo(0.6f)
        compose.onNodeWithText("Today").assertIsDisplayed()
        backGesture.complete()

        compose.onNodeWithText("Today").assertIsNotDisplayed()
        assertEquals(closed, title.getBoundsInRoot().left)
        assertEquals(0, backsAtRoot)
    }

    @Test
    fun aCancelledBackGestureLeavesTheDrawerOpenForTheNextBack() {
        var backsAtRoot = 0
        showSession(onBackAtRoot = { backsAtRoot++ })
        val title = compose.onNodeWithText("Lemma")
        compose.onNodeWithContentDescription("Show sessions").performClick()
        val open = title.getUnclippedBoundsInRoot().left

        backGesture.swipeTo(0.6f)
        backGesture.cancel()

        compose.onNodeWithText("Today").assertIsDisplayed()
        assertEquals(open, title.getUnclippedBoundsInRoot().left)
        assertEquals(0, backsAtRoot)

        Espresso.pressBack()
        compose.onNodeWithText("Today").assertIsNotDisplayed()
        assertEquals(0, backsAtRoot)
    }

    @Test
    fun backClosesTheDrawerWhileItStillOpens() {
        var backsAtRoot = 0
        showSession(onBackAtRoot = { backsAtRoot++ })

        compose.mainClock.autoAdvance = false
        compose.onNodeWithContentDescription("Show sessions").performClick()
        repeat(3) { compose.mainClock.advanceTimeByFrame() }
        Espresso.pressBack()
        compose.mainClock.autoAdvance = true

        compose.onNodeWithText("Today").assertIsNotDisplayed()
        assertEquals(0, backsAtRoot)
    }

    @Test
    fun backClosesTheModelSheet() {
        var backsAtRoot = 0
        showSession(onBackAtRoot = { backsAtRoot++ })

        compose.onNodeWithText("gpt-4o").performClick()
        compose.onNodeWithText("Manage providers").assertIsDisplayed()
        Espresso.pressBack()
        compose.onNodeWithText("Manage providers").assertDoesNotExist()
        assertEquals(0, backsAtRoot)
    }

    @Test
    fun backAtTheRootLeavesAStreamingTurnRunning() {
        val frames = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        var backsAtRoot = 0
        showSession(onBackAtRoot = { backsAtRoot++ })
        compose.onNode(hasSetTextAction()).performTextInput("Hello")
        compose.onNodeWithContentDescription("Send").performClick()
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "message-1", content = "Hello"),
                sampleStepStarted(2, "a1", "message-1"),
                sampleTextDelta(3, 0, "Still"),
            )
        )
        waitForText("Still")

        Espresso.pressBack()
        assertEquals(1, backsAtRoot)

        frames.trySend(sampleWatchFrame(sampleTextDelta(4, 0, " streaming")))
        waitForText("Still streaming")
        assertEquals(0, api.calls.count { it.name == "abortSession" })
    }

    @Test
    fun theDrawerShowsEachSessionsTimeOrItsMarker() {
        val juneNoonUtc = 1_592_222_400_000L
        showSession(
            sampleSession(
                "live",
                "Live",
                updatedAt = System.currentTimeMillis(),
                activeMessageId = "q1",
            ),
            sampleSession("june", "June", updatedAt = juneNoonUtc),
        )

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithContentDescription("Running").assertIsDisplayed()
        compose.onNodeWithText("2020-06-15").assertIsDisplayed()
    }

    @Test
    fun finishedAndFailedRowsShowTheirMarkerInPlaceOfTheTime() {
        compose.setContent {
            LemmaTheme {
                Column {
                    for (marker in listOf(SessionMarker.FINISHED, SessionMarker.FAILED)) {
                        SessionRow(
                            session = sampleSession(marker.name),
                            time = "09:05",
                            marker = marker,
                            selected = false,
                            onSelect = {},
                            onRename = {},
                            onDelete = {},
                        )
                    }
                }
            }
        }

        compose.onNodeWithContentDescription("Unread reply").assertIsDisplayed()
        compose.onNodeWithContentDescription("Last reply failed").assertIsDisplayed()
        compose.onNodeWithText("09:05").assertDoesNotExist()
    }

    @Test
    fun theDrawerSwitchesSessionsGroupedByDay() {
        val day = 24 * 60 * 60 * 1_000L
        val now = System.currentTimeMillis()
        api.onListMessages = { sessionId ->
            sampleMessageTree(
                listOf(
                    sampleMessage("$sessionId-q", MessageRole.USER),
                    sampleMessage(
                            "$sessionId-a",
                            MessageRole.ASSISTANT,
                            parentId = "$sessionId-q",
                        )
                        .copy(blocks = listOf(callOf("c1", "shell", "{}"))),
                ),
                leafId = "$sessionId-a",
            )
        }
        showSession(
            sampleSession("call", "Call", updatedAt = now - day),
            sampleSession("plan", "Plan", updatedAt = now - 3 * day),
        )

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Yesterday").assertIsDisplayed()
        compose.onNodeWithText("Last 7 days").assertIsDisplayed()
        compose.onNodeWithText("Plan").performClick()
        waitForText("plan-q")
        compose.onNodeWithText("Ran {}").assertExists()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("New session").performClick()
        compose.onNodeWithText("plan-q").assertDoesNotExist()
        compose.onNodeWithText("Type a message…").assertIsDisplayed()
        compose.onNodeWithContentDescription("New session").assertDoesNotExist()
    }

    @Test
    fun theTopBarStartsANewSessionWhileOneIsOpen() {
        api.onListMessages = { sessionId ->
            sampleMessageTree(
                listOf(sampleMessage("$sessionId-q", MessageRole.USER)),
                leafId = "$sessionId-q",
            )
        }
        showSession(trip)
        compose.onNodeWithContentDescription("New session").assertDoesNotExist()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Trip").performClick()
        waitForText("trip-q")

        compose.onNodeWithContentDescription("New session").assertIsDisplayed().performClick()
        compose.onNodeWithText("trip-q").assertDoesNotExist()
        compose.onNodeWithText("Type a message…").assertIsDisplayed()
        compose.onNodeWithContentDescription("New session").assertDoesNotExist()
    }

    @Test
    fun readingOlderMessagesIsNotInterruptedUntilAskedToReturn() {
        val history =
            (1..30).flatMap { index ->
                val prevAssistant = if (index == 1) null else "a${index - 1}"
                listOf(
                    sampleMessage(
                        "q$index",
                        MessageRole.USER,
                        parentId = prevAssistant,
                    ),
                    sampleMessage(
                        "a$index",
                        MessageRole.ASSISTANT,
                        parentId = "q$index",
                    ),
                )
            }
        val q31 = sampleMessage("q31", MessageRole.USER, parentId = "a30")
        val running = sampleMessage("a31", MessageRole.ASSISTANT, parentId = "q31").withText("")
        api.onListMessages = {
            sampleMessageTree(
                history + listOf(q31, running),
                leafId = "a31",
                activeMessageId = "q31",
            )
        }
        val frames = Channel<SessionFrame>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showSession(sampleSession("long", "Long"))
        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Long").performClick()
        waitForText("q31")

        compose
            .onNode(hasScrollToIndexAction() and hasAnyDescendant(hasText("q31")))
            .performTouchInput {
                swipeDown()
                swipeDown()
            }
        frames.trySend(
            sampleWatchFrame(
                sampleTurnStarted(1, "q31", parentId = "a30", content = "q31"),
                sampleStepStarted(2, "a31", "q31"),
                sampleStepStarted(3, "a32", "a31"),
                sampleTextDelta(4, 0, "Still here"),
            )
        )
        compose.onNodeWithText("Still here").assertDoesNotExist()

        compose.onNodeWithContentDescription("Scroll to latest").performClick()
        waitForText("Still here")
        compose.onNodeWithText("Still here").assertIsDisplayed()
        compose.onNodeWithContentDescription("Scroll to latest").assertDoesNotExist()
    }
}
