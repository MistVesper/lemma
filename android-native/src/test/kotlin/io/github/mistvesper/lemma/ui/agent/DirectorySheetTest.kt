package io.github.mistvesper.lemma.ui.agent

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.remember
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.lifecycle.SavedStateHandle
import androidx.test.espresso.Espresso
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.answeredFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleMessageTree
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.client.sampleWorkspace
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.ListDirectoriesReply
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.SessionControl
import io.github.mistvesper.lemma.core.Workspace
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.data.inMemoryPreferences
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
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
    private val workspaces = mutableListOf<Workspace>()

    private fun agent(openSessionId: String?) =
        AgentViewModel(
            api = api,
            settings =
                SettingsRepository(inMemoryPreferences()).apply { setOpenSessionId(openSessionId) },
            savedState = SavedStateHandle(),
            defaultDispatcher = Dispatchers.Main.immediate,
        )

    private fun showStage(): AgentViewModel {
        val viewModel = agent(openSessionId = null)
        compose.setContent {
            LemmaTheme {
                SessionStage(
                    viewModel = viewModel,
                    sessionTitle = null,
                    createSession = api::createSession,
                    onOpenDrawer = {},
                    onManageProviders = {},
                    onOpenEndpoint = {},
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

    /** Opens the sheet of the session not created yet, on a host that lets the app list nothing. */
    private fun openWorkspaces() {
        api.onListDirectories = { ListDirectoriesReply(null, null, emptyList()) }
        api.onListWorkspaces = { workspaces.toList() }
        api.onCreateWorkspace = { sampleWorkspace(it).also(workspaces::add) }
        showStage()
        compose.onNodeWithText("Default workspace").performClick()
    }

    private fun inSheet(text: String) = compose.onNode(hasText(text) and hasAnyAncestor(isDialog()))

    private fun workspaceRow(name: String) = compose.onNode(hasText(name) and isToggleable())

    private fun workspacePath() = compose.onNode(hasText("/workspaces/", substring = true))

    @Test
    fun aRestoredSessionOffersNoDirectoriesUntilTheListTellsThem() {
        api.onListWorkspaces = { listOf(sampleWorkspace("lab")) }
        val viewModel = agent(openSessionId = "trip")
        compose.setContent {
            LemmaTheme {
                DirectorySheet(
                    directories = viewModel.directories,
                    enabled = viewModel.canEditSession,
                    snackbar = remember { SnackbarHostState() },
                    onDismiss = {},
                )
            }
        }

        inSheet("Directories").assertIsDisplayed()
        assertTrue(viewModel.canEditSession)
        val changing =
            listOf("Workspaces", "lab", "Directories on this device", "Add current directory")
        for (text in changing + "Default workspace") inSheet(text).assertDoesNotExist()

        compose.runOnIdle { viewModel.followListed(listOf(trip)) }

        inSheet("/home/code").assertIsDisplayed()
        compose.onNodeWithContentDescription("Remove code").assertIsEnabled()
        for (text in changing) inSheet(text).assertExists()
        workspaceRow("lab").assertIsOff()
    }

    @Test
    fun directoriesAreFoundByWalkingAndPickedForANewSession() {
        showStage()

        compose.onNodeWithText("Default workspace").performClick()
        inSheet("Default workspace").assertIsDisplayed()
        compose.onNodeWithContentDescription("Parent directory").assertDoesNotExist()
        inSheet("notes").performClick()
        inSheet("No subdirectories").assertIsDisplayed()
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

        inSheet("This directory holds Lemma's internal data. Choose another one.")
            .assertIsDisplayed()
        compose.onNodeWithContentDescription("Remove code").assertIsEnabled()
    }

    @Test
    fun aCreatedWorkspaceIsPutToUseUnderItsNameAlone() {
        openWorkspaces()
        inSheet("No workspaces yet").assertIsDisplayed()

        compose.onNode(hasSetTextAction() and hasAnyAncestor(isDialog())).performTextInput("lab")
        inSheet("Create workspace").performClick()

        inSheet("Workspace name").assertIsDisplayed()
        workspaceRow("lab").assertIsOn()
        compose.onNodeWithContentDescription("Remove lab").assertDoesNotExist()
        compose.onNodeWithContentDescription("Delete workspace lab").assertIsNotEnabled()
        inSheet("Use default workspace").assertIsDisplayed()
        workspacePath().assertDoesNotExist()
        workspaceRow("lab").performClick()
        workspaceRow("lab").assertIsOff()
        compose.onNodeWithContentDescription("Delete workspace lab").assertIsEnabled()
        inSheet("Default workspace").assertIsDisplayed()

        workspaceRow("lab").performClick()
        workspaceRow("lab").assertIsOn()
    }

    @Test
    fun aRefusedWorkspaceNameShowsItsRuleInTheSheet() {
        openWorkspaces()
        val taken = fieldFailure(listOf(violation(Field.WorkspaceName, FieldRule.TAKEN)))
        api.onCreateWorkspace = { throw ServiceException(taken) }

        compose.onNode(hasSetTextAction() and hasAnyAncestor(isDialog())).performTextInput("lab")
        inSheet("Create workspace").performClick()

        inSheet("Workspace name is already taken").assertIsDisplayed()
    }

    @Test
    fun aWorkspaceIsDeletedOnceConfirmedAndUnused() {
        workspaces += sampleWorkspace("lab")
        openWorkspaces()
        val delete = compose.onNodeWithContentDescription("Delete workspace lab")

        delete.performClick()
        inSheet("Delete workspace lab?").assertIsDisplayed()
        inSheet("All files in it will be deleted.").assertIsDisplayed()
        inSheet("Cancel").performClick()
        assertEquals(0, api.calls.count { it.name == "deleteWorkspace" })

        val inUse = answeredFailure(FailureReason.WorkspaceInUse)
        api.onDeleteWorkspace = { throw ServiceException(inUse) }
        delete.performClick()
        inSheet("Delete").performClick()
        inSheet(
                "A session uses this workspace. Remove it from the session or delete the session first."
            )
            .assertIsDisplayed()

        api.onDeleteWorkspace = { name -> workspaces.removeAll { it.name == name } }
        delete.performClick()
        inSheet("Delete").performClick()
        inSheet("No workspaces yet").assertIsDisplayed()
    }

    @Test
    fun aBoundWorkspaceNeverShowsItsPathWhileAHostDirectoryDoes() {
        val listed = CompletableDeferred<Unit>()
        val lab = sampleWorkspace("lab")
        api.onListWorkspaces = {
            listed.await()
            listOf(lab)
        }
        val viewModel = showStage()
        val both = trip.copy(directories = listOf("/home/code", lab.path))
        compose.runOnIdle { viewModel.selectSession(both) }
        compose.onNodeWithText("2 directories").performClick()

        inSheet("lab").assertIsDisplayed()
        workspacePath().assertDoesNotExist()
        listed.complete(Unit)
        inSheet("/home/code").assertIsDisplayed()
        inSheet("lab").assertIsOn()
        compose.onNodeWithContentDescription("Delete workspace lab").assertIsNotEnabled()
        workspacePath().assertDoesNotExist()
    }

    @Test
    fun hostDirectoriesShowOnlyWhereTheHostListsAny() {
        openWorkspaces()
        inSheet("Directories on this device").assertDoesNotExist()
        inSheet("No subdirectories").assertDoesNotExist()
        inSheet("Add current directory").assertDoesNotExist()

        api.onListDirectories = { placeOf("/", parent = null, "sdcard").copy(current = null) }
        Espresso.pressBack()
        compose.onNodeWithText("Default workspace").performClick()

        inSheet("Directories on this device").assertIsDisplayed()
        inSheet("sdcard").assertIsDisplayed()
        inSheet("Add current directory").assertDoesNotExist()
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

    /** The sheet shows the bound directories alone and changes none. */
    private fun assertLocked() {
        inSheet("/home/code").assertIsDisplayed()
        inSheet("Use default workspace").assertIsNotEnabled()
        compose.onNodeWithContentDescription("Remove code").assertIsNotEnabled()
        inSheet("Workspaces").assertDoesNotExist()
        inSheet("Directories on this device").assertDoesNotExist()
        inSheet("Add current directory").assertDoesNotExist()
    }
}
