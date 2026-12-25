package io.github.mistvesper.lemma.ui.environment

import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.espresso.Espresso
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.sampleEnvironment
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.EnvVar
import io.github.mistvesper.lemma.core.Environment
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.ShellOption
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w411dp-h891dp")
class EnvironmentScreenTest {

    @get:Rule val compose = createComposeRule()

    private val empty = sampleEnvironment()
    private val api = FakeLemmaApi()

    private fun showScreen(onBack: () -> Unit = {}) {
        val viewModel = EnvironmentViewModel(api)
        compose.setContent { LemmaTheme { EnvironmentScreen(viewModel, onBack) } }
    }

    /** The text field number [index] of the page, from top to bottom. */
    private fun field(index: Int) = compose.onAllNodes(hasSetTextAction())[index].performScrollTo()

    private fun click(text: String) {
        compose.onNodeWithText(text).performScrollTo().performClick()
    }

    @Test
    fun aFailedLoadIsRetriedAndBackLeavesThePage() {
        val answer = CompletableDeferred<Environment>()
        api.onGetEnvironment = { answer.await() }
        var backed = false
        showScreen(onBack = { backed = true })
        compose.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).assertExists()

        api.onGetEnvironment = { empty }
        answer.completeExceptionally(ServiceException(engineDisconnectedFailure()))
        compose.onNodeWithText("Connection failed, try again").assertIsDisplayed()
        compose.onNodeWithText("Retry").performClick()
        compose.onNodeWithText("No directories added.").assertIsDisplayed()
        compose.onNodeWithText("No variables added.").performScrollTo().assertIsDisplayed()

        compose.onNodeWithContentDescription("Back").performClick()
        assertTrue(backed)
    }

    @Test
    fun addedRowsAreSavedAndShownAsStored() {
        val answer = CompletableDeferred<Environment>()
        api.onUpdateEnvironment = { _, _, _ -> answer.await() }
        showScreen()
        compose.onNodeWithText("Save").assertDoesNotExist()

        click("Add directory")
        field(0).performTextInput(" /opt/bin ")
        click("Add variable")
        field(1).performTextInput("TOKEN")
        field(2).performTextInput("secret")
        compose.onNodeWithText("No directories added.").assertDoesNotExist()
        compose.onNodeWithText("Save").performClick()

        compose.onNodeWithText(" /opt/bin ").assertIsNotEnabled()
        compose.onNodeWithText("Saving…").assertIsNotEnabled()
        answer.complete(sampleEnvironment(listOf("/opt/bin"), listOf(EnvVar("TOKEN", "secret"))))
        compose.onNodeWithText("Environment saved").assertIsDisplayed()
        compose.onNodeWithText("/opt/bin").performScrollTo().assertIsDisplayed()
        compose.onNodeWithText("secret").performScrollTo().assertIsDisplayed()
        compose.onNodeWithText("You have unsaved changes.").assertDoesNotExist()
        assertEquals(
            Call(
                "updateEnvironment",
                null,
                listOf(" /opt/bin "),
                listOf(EnvVar("TOKEN", "secret")),
            ),
            api.calls.last(),
        )
    }

    @Test
    fun removedRowsLeaveTheOthersInPlaceAndCancelRestoresThem() {
        api.onGetEnvironment = {
            sampleEnvironment(listOf("/a", "/b"), listOf(EnvVar("ONE", "1"), EnvVar("TWO", "2")))
        }
        showScreen()

        compose.onNodeWithContentDescription("Remove /a").performClick()
        compose.onNodeWithContentDescription("Remove ONE").performScrollTo().performClick()
        compose.onNodeWithText("/a").assertDoesNotExist()
        compose.onNodeWithText("/b").assertExists()
        compose.onNodeWithText("2").assertExists()
        compose.onNodeWithText("Cancel").performClick()

        compose.onNodeWithText("/a").assertExists()
        compose.onNodeWithText("ONE").assertExists()
        assertEquals(0, api.calls.count { it.name == "updateEnvironment" })
    }

    @Test
    fun leavingWithUnsavedEditsAsksToDiscardThem() {
        api.onGetEnvironment = { sampleEnvironment(listOf("/a"), emptyList()) }
        var backs = 0
        showScreen(onBack = { backs++ })
        val question = "The environment changes on this page will be lost."
        click("Add directory")
        field(1).performTextInput("/b")

        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithText(question).assertIsDisplayed()
        compose.onNodeWithText("Keep editing").performClick()
        compose.onNodeWithText(question).assertDoesNotExist()
        compose.onNodeWithText("/b").assertExists()
        assertEquals(0, backs)

        Espresso.pressBack()
        compose.onNodeWithText(question).assertIsDisplayed()
        assertEquals(0, backs)
        compose.onNodeWithText("Discard").performClick()

        compose.onNodeWithText(question).assertDoesNotExist()
        compose.onNodeWithText("/b").assertDoesNotExist()
        assertEquals(1, backs)
        assertEquals(0, api.calls.count { it.name == "updateEnvironment" })
    }

    @Test
    fun aRefusedSaveMarksItsRowsAndKeepsTheEdits() {
        api.onGetEnvironment = { sampleEnvironment(listOf("/a"), listOf(EnvVar("ONE", "1"))) }
        api.onUpdateEnvironment = { _, _, _ ->
            throw ServiceException(
                fieldFailure(
                    listOf(
                        violation(Field.EnvironmentPath(1), FieldRule.REQUIRED),
                        violation(Field.EnvironmentVariableKey(0), FieldRule.MALFORMED),
                        violation(Field.EnvironmentVariableValue(0), FieldRule.MALFORMED),
                    )
                )
            )
        }
        showScreen()

        click("Add directory")
        compose.onNodeWithText("Save").performClick()

        listOf(
                "PATH directory is required",
                "Variable name is not in a valid format",
                "Variable value is not in a valid format",
            )
            .forEach { compose.onNodeWithText(it).performScrollTo().assertIsDisplayed() }
        compose.onNodeWithText("You have unsaved changes.").assertIsDisplayed()
        compose.onNodeWithText("Environment saved").assertDoesNotExist()

        field(1).performTextInput("/b")
        compose.onNodeWithText("PATH directory is required").assertDoesNotExist()
        compose.onNodeWithText("Variable name is not in a valid format").assertExists()
    }

    @Test
    fun anInstalledShellIsChosenAndSaved() {
        showScreen()
        compose.onNodeWithText("Auto (Bash)").assertIsSelected()

        click("POSIX sh")
        compose.onNodeWithText("Save").performClick()

        compose.onNodeWithText("POSIX sh").assertIsSelected()
        compose.onNodeWithText("Auto (Bash)").assertIsNotSelected()
        assertEquals(
            Call("updateEnvironment", "sh", emptyList<String>(), emptyList<EnvVar>()),
            api.calls.last(),
        )
    }

    @Test
    fun theOnlyShellOfAHostIsReadOnly() {
        api.onGetEnvironment = {
            empty.copy(
                resolvedShell = "sh",
                availableShells = listOf(ShellOption("sh", "POSIX sh")),
            )
        }
        showScreen()

        compose.onNodeWithText("Auto (POSIX sh)").assertIsSelected().assertIsNotEnabled()
        compose.onNodeWithText("POSIX sh").assertDoesNotExist()
    }
}
