package io.github.mistvesper.lemma.ui.agent

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.lifecycle.SavedStateHandle
import androidx.test.espresso.Espresso
import com.russhwolf.settings.MapSettings
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.answeredFailure
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageTree
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.SessionControl
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.flow
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w411dp-h891dp")
class DirectorySheetTest {

    @get:Rule val compose = createComposeRule()

    private val api =
        FakeLemmaApi().apply {
            onListProviders = { listOf(sampleProvider("openai", "gpt-4o")) }
            onListDirectories = { path ->
                when (path) {
                    null,
                    "/home" -> placeOf("/home", parent = null, "code", "notes")
                    else -> placeOf(path, parent = "/home")
                }
            }
        }
    private val trip = sampleSession("trip", "Trip", directories = listOf("/home/code"))

    private fun showStage(): AgentViewModel {
        val viewModel =
            AgentViewModel(
                api = api,
                settings = SettingsRepository(MapSettings()),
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
                    onManageProviders = {},
                    onOpenProvider = {},
                )
            }
        }
        return viewModel
    }

    /** Opens [trip] and the sheet of its directories. */
    private fun openTripDirectories() {
        val viewModel = showStage()
        compose.runOnIdle { viewModel.selectSession(trip) }
        compose.onNodeWithText("code").performClick()
        compose.onNodeWithText("Directories").assertIsDisplayed()
    }

    private fun inSheet(text: String) = compose.onNode(hasText(text) and hasAnyAncestor(isDialog()))

    @Test
    fun directoriesAreFoundByWalkingAndPickedForANewSession() {
        showStage()

        compose.onNodeWithText("Default workspace").performClick()
        inSheet("Default workspace").assertIsDisplayed()
        compose.onNodeWithContentDescription("Parent directory").assertDoesNotExist()
        inSheet("notes").performClick()
        inSheet("No subdirectories.").assertIsDisplayed()
        inSheet("Add current directory").performClick()
        inSheet("Default workspace").assertDoesNotExist()
        inSheet("Add current directory").assertIsNotEnabled()

        compose.onNodeWithContentDescription("Parent directory").performClick()
        inSheet("code").performClick()
        inSheet("Add current directory").performClick()
        Espresso.pressBack()
        compose.onNodeWithText("2 directories").performClick()
        compose.onNodeWithContentDescription("Remove notes").performClick()
        Espresso.pressBack()

        compose.onNodeWithText("code").assertIsDisplayed()
        assertEquals(
            listOf(null, "/home/notes", "/home", "/home/code", "/home/code"),
            api.calls.filter { it.name == "listDirectories" }.map { it.args.single() },
        )
    }

    @Test
    fun anOpenSessionReturnsToItsWorkspace() {
        openTripDirectories()

        inSheet("Use default workspace").performClick()

        inSheet("Default workspace").assertIsDisplayed()
        assertEquals(Call("setSessionDirectories", "trip", emptyList<String>()), api.calls.last())
    }

    @Test
    fun aRefusedDirectoryShowsWhyInsideTheSheet() {
        val forbidden = answeredFailure(FailureReason.DataDirForbidden)
        api.onSetSessionDirectories = { _, _ -> throw ServiceException(forbidden) }
        openTripDirectories()

        inSheet("Add current directory").performClick()

        inSheet(
                "Lemma's internal data outside workspaces can't be added to a session, " +
                    "choose another directory"
            )
            .assertIsDisplayed()
        compose.onNodeWithContentDescription("Remove code").assertIsEnabled()
    }

    @Test
    fun aRunningTurnLocksTheDirectories() {
        api.onWatchSession = { _, _, _ -> flow { awaitCancellation() } }
        api.onListMessages = {
            sampleMessageTree(
                listOf(sampleMessage("q1", MessageRole.USER)),
                activeMessageId = "q1",
            )
        }
        openTripDirectories()

        assertLocked()
    }

    @Test
    fun aSessionAnotherClientControlsKeepsItsDirectories() {
        api.onListMessages = {
            sampleMessageTree(emptyList(), control = SessionControl.ELSEWHERE)
        }
        openTripDirectories()

        assertLocked()
    }

    /** The sheet shows and lists directories but changes none. */
    private fun assertLocked() {
        inSheet("Add current directory").assertIsNotEnabled()
        inSheet("Use default workspace").assertIsNotEnabled()
        compose
            .onNode(hasContentDescription("Remove code") and hasAnyAncestor(isDialog()))
            .assertIsNotEnabled()
        inSheet("notes").performClick()
        inSheet("No subdirectories.").assertIsDisplayed()
    }
}
