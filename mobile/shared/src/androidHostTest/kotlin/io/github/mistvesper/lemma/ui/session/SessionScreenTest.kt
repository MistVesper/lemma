package io.github.mistvesper.lemma.ui.session

import androidx.compose.foundation.layout.Column
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotDisplayed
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
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.lifecycle.SavedStateHandle
import androidx.test.espresso.Espresso
import com.russhwolf.settings.MapSettings
import io.github.mistvesper.gen.lemma.v1.FieldViolation
import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.gen.lemma.v1.WatchSessionResponse
import io.github.mistvesper.gen.lemma.v1.contentBlock
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.toolCallBlock
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageTree
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.client.sampleStepStarted
import io.github.mistvesper.lemma.client.sampleTextDelta
import io.github.mistvesper.lemma.client.sampleTurnStarted
import io.github.mistvesper.lemma.client.sampleWatchFrame
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.client.withText
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.agent.AgentViewModel
import io.github.mistvesper.lemma.ui.agent.SessionStage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.consumeAsFlow
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class SessionScreenTest {

    @get:Rule val compose = createComposeRule()

    private val api =
        FakeLemmaApi().apply {
            onListProviders = { listOf(sampleProvider("openai", "gpt-4o")) }
            onListSessions = {
                listOf(
                    sampleSession("trip", "Trip", updatedAt = System.currentTimeMillis()),
                    sampleSession("old", "Old", updatedAt = 0),
                )
            }
        }

    private fun showSession() {
        val agent =
            AgentViewModel(
                api = api,
                settings = SettingsRepository(MapSettings()),
                savedState = SavedStateHandle(),
                defaultDispatcher = kotlinx.coroutines.Dispatchers.Main.immediate,
                commitIntervalMillis = 0L,
            )
        val sessions = SessionListViewModel(api, agent)
        compose.setContent {
            LemmaTheme {
                SessionScreen(
                    sessions = sessions,
                    openSessionId = agent.openSession?.id,
                    onNewSession = agent::newSession,
                    onOpenSettings = {},
                ) { openDrawer ->
                    SessionStage(
                        viewModel = agent,
                        sessionTitle = sessions.currentSession?.title,
                        createSession = sessions::createSession,
                        onOpenDrawer = openDrawer,
                        onManageProviders = {},
                        onOpenProvider = {},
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
        compose.onNodeWithText("Paris").assertIsDisplayed()

        compose.onAllNodesWithContentDescription("More actions")[1].performClick()
        compose.onNodeWithText("Delete permanently").performClick()
        compose.onNodeWithText("Permanently delete this session?").assertIsDisplayed()
        compose.onAllNodesWithText("Delete permanently")[0].performClick()
        compose.onNodeWithText("Old").assertDoesNotExist()

        assertEquals(
            listOf(Call("renameSession", "trip", "Paris"), Call("deleteSession", "old")),
            api.calls.filter { it.name == "renameSession" || it.name == "deleteSession" },
        )
    }

    @Test
    fun aRenameTheEngineRejectsKeepsTheDialogOpenWithTheViolation() {
        api.onRenameSession = { _, _ ->
            throw ServiceException(
                fieldFailure(
                    listOf(
                        violation(
                            FieldViolation.Field.FIELD_SESSION_TITLE,
                            FieldViolation.Rule.RULE_REQUIRED,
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
        val deferred = CompletableDeferred<List<Session>>()
        api.onListSessions = { deferred.await() }
        showSession()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).assertExists()
        deferred.completeExceptionally(ServiceException(engineDisconnectedFailure()))
        waitForText("Connection failed, try again")

        api.onListSessions = { listOf(sampleSession("trip", "Trip")) }
        compose.onNodeWithText("Retry").performClick()
        waitForText("Trip")
    }

    @Test
    fun backClosesTheOpenDrawer() {
        showSession()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Today").assertIsDisplayed()
        Espresso.pressBack()
        compose.onNodeWithText("Today").assertIsNotDisplayed()
        compose.onNodeWithText("How can I help you today?").assertIsDisplayed()
    }

    @Test
    fun backClosesTheModelSheet() {
        showSession()

        compose.onNodeWithText("gpt-4o").performClick()
        compose.onNodeWithText("Manage providers").assertIsDisplayed()
        Espresso.pressBack()
        compose.onNodeWithText("Manage providers").assertDoesNotExist()
    }

    @Test
    fun theDrawerShowsEachSessionsTimeOrItsMarker() {
        val juneNoonUtc = 1_592_222_400_000L
        api.onListSessions = {
            listOf(
                sampleSession(
                    "live",
                    "Live",
                    updatedAt = System.currentTimeMillis(),
                    activeMessageId = "q1",
                ),
                sampleSession("june", "June", updatedAt = juneNoonUtc),
            )
        }
        showSession()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithContentDescription("Running").assertIsDisplayed()
        compose.onNodeWithText("2020-06-15").assertIsDisplayed()
    }

    @Test
    fun finishedAndFailedRowsShowTheirMarkerInPlaceOfTheTime() {
        compose.setContent {
            LemmaTheme {
                Column {
                    for (marker in listOf(SessionMarker.Finished, SessionMarker.Failed)) {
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

        compose.onNodeWithContentDescription("Reply finished, not viewed").assertIsDisplayed()
        compose.onNodeWithContentDescription("Last reply failed").assertIsDisplayed()
        compose.onNodeWithText("09:05").assertDoesNotExist()
    }

    @Test
    fun theDrawerSwitchesSessionsGroupedByDay() {
        val day = 24 * 60 * 60 * 1_000L
        val now = System.currentTimeMillis()
        api.onListSessions = {
            listOf(
                sampleSession("call", "Call", updatedAt = now - day),
                sampleSession("plan", "Plan", updatedAt = now - 3 * day),
            )
        }
        api.onListMessages = { sessionId ->
            sampleMessageTree(
                listOf(
                    sampleMessage("$sessionId-q", MessageRole.MESSAGE_ROLE_USER),
                    sampleMessage(
                            "$sessionId-a",
                            MessageRole.MESSAGE_ROLE_ASSISTANT,
                            parentId = "$sessionId-q",
                        )
                        .copy {
                            blocks.clear()
                            blocks += contentBlock {
                                toolCall = toolCallBlock {
                                    id = "c1"
                                    name = "bash"
                                    arguments = "{}"
                                }
                            }
                        },
                ),
                leafId = "$sessionId-a",
            )
        }
        showSession()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("Yesterday").assertIsDisplayed()
        compose.onNodeWithText("Last 7 days").assertIsDisplayed()
        compose.onNodeWithText("Plan").performClick()
        waitForText("plan-q")
        compose.onNodeWithText("ran {}").assertExists()

        compose.onNodeWithContentDescription("Show sessions").performClick()
        compose.onNodeWithText("New session").performClick()
        compose.onNodeWithText("How can I help you today?").assertIsDisplayed()
    }

    @Test
    fun readingOlderMessagesIsNotInterruptedUntilAskedToReturn() {
        val history =
            (1..30).flatMap { index ->
                val prevAssistant = if (index == 1) null else "a${index - 1}"
                listOf(
                    sampleMessage(
                        "q$index",
                        MessageRole.MESSAGE_ROLE_USER,
                        parentId = prevAssistant,
                    ),
                    sampleMessage(
                        "a$index",
                        MessageRole.MESSAGE_ROLE_ASSISTANT,
                        parentId = "q$index",
                    ),
                )
            }
        val q31 = sampleMessage("q31", MessageRole.MESSAGE_ROLE_USER, parentId = "a30")
        val running =
            sampleMessage("a31", MessageRole.MESSAGE_ROLE_ASSISTANT, parentId = "q31").withText("")
        api.onListSessions = { listOf(sampleSession("long", "Long")) }
        api.onListMessages = {
            sampleMessageTree(
                history + listOf(q31, running),
                leafId = "a31",
                activeMessageId = "q31",
            )
        }
        val frames = Channel<WatchSessionResponse>(Channel.UNLIMITED)
        api.onWatchSession = { _, _, _ -> frames.consumeAsFlow() }
        showSession()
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
