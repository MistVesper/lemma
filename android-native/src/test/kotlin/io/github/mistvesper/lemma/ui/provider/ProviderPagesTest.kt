package io.github.mistvesper.lemma.ui.provider

import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.isPopup
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.rememberNavController
import androidx.test.espresso.Espresso
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.client.samplePredefinedProvider
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderSource
import io.github.mistvesper.lemma.core.UpdateProviderRequest
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlinx.coroutines.CompletableDeferred
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private const val SWITCH_DESCRIPTION =
    "Each format keeps its own base URL, paths, and models. The API key is shared."

@RunWith(RobolectricTestRunner::class)
class ProviderPagesTest {

    @get:Rule val compose = createComposeRule()

    private val stored = mutableListOf<Provider>()
    private val api =
        FakeLemmaApi().apply {
            onListProviders = { stored.toList() }
            onCreateProvider = { req ->
                Provider(
                        id = "provider-${stored.size + 1}",
                        source = ProviderSource.CUSTOM,
                        formats = listOf(req.apiFormat),
                        identifier = req.identifier,
                        name = req.name,
                        enabled = true,
                        apiFormat = req.apiFormat,
                        baseUrl = req.baseUrl,
                        apiPath = req.apiPath,
                        modelsPath = "",
                        apiKey = req.apiKey,
                        models = req.models,
                        presetModified = false,
                    )
                    .also { stored += it }
            }
            onUpdateProvider = { req ->
                val index = stored.indexOfFirst { it.id == req.id }
                stored[index].patched(req).also { stored[index] = it }
            }
            onDeleteProvider = { id -> stored.removeAll { it.id == id } }
        }

    private lateinit var navController: NavHostController

    private fun showProviders() {
        compose.setContent {
            navController = rememberNavController()
            LemmaTheme {
                NavHost(navController = navController, startDestination = ProviderGraph) {
                    providerGraph(navController) { api }
                }
            }
        }
    }

    private fun openStoredProvider(vararg models: String) {
        stored += sampleProvider("p1", *models)
        showProviders()
        compose.onNodeWithText("p1").performClick()
    }

    private fun inDialog(matcher: SemanticsMatcher) =
        compose.onNode(matcher and hasAnyAncestor(isDialog()))

    @Test
    fun aCreatedProviderOpensAndOnlyRefusedChangesAskBeforeLeaving() {
        showProviders()

        compose.onNodeWithText("No providers yet").assertIsDisplayed()
        compose.onNodeWithContentDescription("New provider").performClick()
        val fields = compose.onAllNodes(hasSetTextAction())
        fields[0].performTextInput("my-proxy")
        fields[2].performTextInput("sk-test")
        fields[3].performTextInput("https://api.example.com/v1")
        compose.onNodeWithText("Create").performClick()

        compose.onNodeWithText("my-proxy").assertIsDisplayed()
        compose.onNodeWithText("Enable provider").assertIsDisplayed()
        assertEquals("sk-test", stored.single().apiKey)

        compose
            .onNode(hasText("https://api.example.com/v1") and hasSetTextAction())
            .performScrollTo()
            .performTextReplacement("https://proxy.example.com/v1")
        val update = api.onUpdateProvider
        api.onUpdateProvider = { throw ServiceException(engineDisconnectedFailure()) }
        compose.waitForIdle()
        Espresso.pressBack()
        compose.onNodeWithText("Keep editing").performClick()
        compose.onNodeWithText("Save failed").assertIsDisplayed()
        Espresso.pressBack()
        compose.onNodeWithText("Discard").performClick()
        api.onUpdateProvider = update

        compose.onNodeWithText("Custom").assertIsDisplayed()
        assertEquals("https://api.example.com/v1", stored.single().baseUrl)
        compose.onNodeWithText("my-proxy").performClick()
        compose.onNodeWithContentDescription("More actions").performClick()
        compose.onNodeWithText("Delete provider").performClick()
        compose.onNodeWithText("Delete").performClick()

        compose.onNodeWithText("No providers yet").assertIsDisplayed()
        assertEquals(emptyList(), stored)
    }

    @Test
    fun leavingAPageSavesWhatWasTyped() {
        openStoredProvider("gpt-4o")

        compose
            .onNode(hasText("https://api.example.com/v1") and hasSetTextAction())
            .performScrollTo()
            .performTextReplacement("https://proxy.example.com/v1")
        compose.waitForIdle()
        Espresso.pressBack()

        compose.onNodeWithText("Custom").assertIsDisplayed()
        assertEquals("https://proxy.example.com/v1", stored.single().baseUrl)
    }

    @Test
    fun theConnectionSavesOnDoneAndOnceTheFocusLeavesItsFields() {
        openStoredProvider("gpt-4o")
        fun field(text: String) = compose.onNode(hasText(text) and hasSetTextAction())

        field("https://api.example.com/v1")
            .performScrollTo()
            .performTextReplacement("https://a.dev")
        field("https://a.dev").performImeAction()
        assertEquals("https://a.dev", stored.single().baseUrl)
        compose.onNodeWithText("Saved").assertIsDisplayed()

        field("https://a.dev").performTextReplacement("https://b.dev")
        compose.onAllNodes(hasSetTextAction())[0].performScrollTo().performClick()
        assertEquals("https://a.dev", stored.single().baseUrl)
        compose.onNodeWithContentDescription("Add model").performScrollTo().performClick()
        compose.waitForIdle()
        assertEquals("https://b.dev", stored.single().baseUrl)
    }

    @Test
    fun theSettingsDialogRenamesTheProviderOnceTheServiceAccepts() {
        openStoredProvider("gpt-4o")
        val update = api.onUpdateProvider
        api.onUpdateProvider = { throw ServiceException(engineDisconnectedFailure()) }

        compose.onNodeWithContentDescription("More actions").performClick()
        compose.onNodeWithText("Provider settings").performClick()
        inDialog(hasText("p1") and hasSetTextAction() and isEnabled())
            .performTextReplacement("Work")
        inDialog(hasText("Save")).performClick()
        inDialog(hasText("Connection failed. Try again.")).assertIsDisplayed()
        api.onUpdateProvider = update
        inDialog(hasText("Save")).performClick()

        compose.onNode(isDialog()).assertDoesNotExist()
        compose.onNodeWithText("Work").assertIsDisplayed()
        compose.onNodeWithContentDescription("More actions").performClick()
        compose.onNodeWithText("Provider settings").performClick()
        inDialog(hasText("Cancel")).performClick()
        compose.onNode(isDialog()).assertDoesNotExist()
    }

    @Test
    fun fetchedModelsArePickedAndTheModelListIsEdited() {
        api.onFetchModels = { listOf("gpt-4o", "o3", "o4-mini") }
        openStoredProvider("gpt-4o")

        compose.onNodeWithText("Fetch models").performScrollTo().performClick()
        inDialog(hasSetTextAction()).performTextInput("zzz")
        inDialog(hasText("No matching models")).assertIsDisplayed()
        inDialog(hasSetTextAction()).performTextReplacement("")
        inDialog(hasText("Select all")).performClick()
        inDialog(hasText("Add 2 models")).assertIsDisplayed()
        inDialog(hasText("Select all")).performClick()
        inDialog(hasText("o4-mini")).performClick()
        inDialog(hasText("o4-mini")).performClick()
        inDialog(hasText("o3")).performClick()
        inDialog(hasText("Add 1 model")).performClick()
        compose.onNodeWithText("Fetch models").performClick()
        inDialog(hasContentDescription("Back")).performClick()
        compose.onNode(isDialog()).assertDoesNotExist()
        assertEquals(listOf("gpt-4o", "o3"), stored.single().models.map { it.id })

        compose.onAllNodesWithContentDescription("Remove model")[0].performScrollTo().performClick()
        inDialog(hasText("Remove gpt-4o?")).assertIsDisplayed()
        inDialog(hasText("Cancel")).performClick()
        assertEquals(listOf("gpt-4o", "o3"), stored.single().models.map { it.id })
        compose.onAllNodesWithContentDescription("Remove model")[0].performScrollTo().performClick()
        inDialog(hasText("Remove model")).performClick()
        assertEquals(listOf("o3"), stored.single().models.map { it.id })
        compose.onNodeWithContentDescription("Add model").performScrollTo().performClick()
        compose.onAllNodes(hasSetTextAction()).onLast().performTextInput("custom")
        compose.onAllNodesWithContentDescription("Add model")[1].performScrollTo().performClick()
        compose.onNodeWithContentDescription("Add model").performScrollTo().performClick()
        compose.onNodeWithContentDescription("Cancel").performScrollTo().performClick()

        compose.onNodeWithContentDescription("Cancel").assertDoesNotExist()
        assertEquals(listOf("custom", "o3"), stored.single().models.map { it.id })
    }

    @Test
    fun aModelToolCallingSwitchPersistsThroughUpdate() {
        openStoredProvider("gpt-4o")

        compose
            .onAllNodes(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Switch))[1]
            .performScrollTo()
            .performClick()

        assertFalse(stored.single().models.single().capabilities.tools)
    }

    @Test
    fun theCheckUsesThePickedModelAndFailedRequestsShowTheirReason() {
        api.onCheckProvider = { _, _ -> throw ServiceException(generalFailure("upstream: 502")) }
        openStoredProvider("gpt-4o", "o3")
        val failure = "Internal error"

        compose
            .onNode(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.DropdownList))
            .performScrollTo()
            .performClick()
        compose.onNode(hasText("o3") and hasAnyAncestor(isPopup())).performClick()
        compose.onNodeWithText("Check").performClick()
        compose.onNodeWithText(failure).assertExists()
        compose.onNodeWithContentDescription("Copy details").assertExists()
        assertEquals("o3", api.calls.last().args[1])

        api.onUpdateProvider = { throw ServiceException(requestTimeoutFailure()) }
        api.calls.clear()
        compose
            .onNode(hasText("https://api.example.com/v1") and hasSetTextAction())
            .performScrollTo()
            .performTextReplacement("https://proxy.example.com/v1")
        compose.onNodeWithText("Check").performScrollTo().performClick()
        assertEquals(listOf("updateProvider"), api.calls.map { it.name })

        compose.onNodeWithText("Save failed").performClick()
        compose.onNodeWithText("The request timed out. Try again.").assertIsDisplayed()
        compose.onNodeWithText("Revert changes").performClick()
        compose.onNodeWithText("Save failed").assertDoesNotExist()
        compose.onNode(hasText("https://api.example.com/v1") and hasSetTextAction()).assertExists()
    }

    @Test
    fun predefinedDetailsGateEnablingAndLimitDefaultFormats() {
        stored += samplePredefinedProvider("deepseek", "deepseek-flash", "deepseek-v4-pro")
        showProviders()
        compose.onNodeWithText("Predefined").assertIsDisplayed()
        compose.onNodeWithText("deepseek").performClick()

        compose.onNodeWithText("Add an API key to enable this provider").assertIsDisplayed()
        compose.onNodeWithContentDescription("More actions").assertDoesNotExist()
        compose.onNodeWithText("Built into Lemma and can't be edited").performScrollTo()

        compose.onAllNodes(hasSetTextAction())[0].performTextInput("sk-draft")
        compose.onNodeWithText("Add an API key to enable this provider").assertDoesNotExist()
        compose
            .onAllNodes(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Switch))[0]
            .performClick()
        assertEquals("sk-draft" to true, stored.single().let { it.apiKey to it.enabled })
    }

    @Test
    fun aPredefinedProviderSwitchesBetweenItsFormats() {
        stored +=
            samplePredefinedProvider(
                "deepseek",
                "deepseek-flash",
                formats = listOf(ApiFormat.OPEN_AI_CHAT_COMPLETIONS, ApiFormat.ANTHROPIC_MESSAGES),
            )
        showProviders()
        compose.onNodeWithText("deepseek").performClick()

        compose.onNodeWithText(SWITCH_DESCRIPTION).performScrollTo().assertIsDisplayed()
        compose.onNodeWithText("OpenAI Chat Completions").assertIsSelected()
        compose.onNodeWithText("Anthropic Messages").performScrollTo().performClick()

        compose.onNodeWithText("Anthropic Messages").assertIsSelected()
        assertEquals(ApiFormat.ANTHROPIC_MESSAGES, stored.single().apiFormat)
    }

    @Test
    fun aProviderWithOneFormatShowsItWithoutAChoice() {
        openStoredProvider("gpt-4o")

        compose.onNodeWithText(SWITCH_DESCRIPTION).assertDoesNotExist()
        compose
            .onNodeWithText("OpenAI Chat Completions")
            .performScrollTo()
            .assertIsSelected()
            .assertIsNotEnabled()
        compose.onNodeWithText("Anthropic Messages").assertDoesNotExist()
    }

    @Test
    fun theListWaitsForTheProvidersAndGroupsThemBySource() {
        val providers = CompletableDeferred<List<Provider>>()
        api.onListProviders = { providers.await() }
        showProviders()

        compose.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).assertExists()
        providers.complete(
            listOf(
                samplePredefinedProvider("deepseek"),
                sampleProvider("p1"),
                sampleProvider("p2"),
                sampleProvider("p3", enabled = false),
            )
        )

        compose.onNodeWithText("Predefined").assertIsDisplayed()
        compose.onNodeWithText("Custom").assertIsDisplayed()
        compose.onNode(hasText("p2") and hasText("Enabled")).assertIsDisplayed()
        compose.onNode(hasText("p3") and hasText("Disabled")).assertExists()
        compose.onNode(isToggleable()).assertDoesNotExist()
    }

    @Test
    fun predefinedModelsNoteTheirToolCallingWithoutASwitch() {
        val chat = sampleModel("chat")
        val plain = sampleModel("plain")
        compose.setContent {
            LemmaTheme {
                PredefinedModelList(
                    listOf(
                        chat.copy(capabilities = chat.capabilities.copy(tools = true)),
                        plain.copy(capabilities = plain.capabilities.copy(tools = false)),
                    )
                )
            }
        }

        compose.onAllNodesWithText("Tool calling").assertCountEquals(1)
        compose.onNode(isToggleable()).assertDoesNotExist()
    }

    @Test
    fun aFailedListShowsItsReasonAndRetries() {
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        showProviders()

        compose.onNodeWithText("Connection failed. Try again.").assertIsDisplayed()
        api.onListProviders = { listOf(sampleProvider("p1")) }
        compose.onNodeWithText("Retry").performClick()

        compose.onNodeWithText("p1").assertIsDisplayed()
    }

    @Test
    fun aProviderPageWaitsForTheListAndLeavesWhenTheProviderIsGone() {
        val providers = CompletableDeferred<List<Provider>>()
        api.onListProviders = { providers.await() }
        showProviders()

        compose.runOnUiThread { navController.navigate(ProviderDetailRoute("gone")) }
        compose.onNodeWithText("AI providers").assertIsDisplayed()
        compose.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).assertExists()
        providers.complete(emptyList())

        compose.onNodeWithText("No providers yet").assertIsDisplayed()
    }

    @Test
    fun aProviderPageLeavesWhenTheListFailsToLoad() {
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        showProviders()
        compose.runOnUiThread { navController.navigate(ProviderDetailRoute("gone")) }
        compose.onNodeWithText("Connection failed. Try again.").assertIsDisplayed()
    }

    @Test
    fun theNewProviderFormShowsTheGoogleGenerativeAiPathHintAndTheViolationsTheEngineReports() {
        api.onCreateProvider = {
            throw ServiceException(
                fieldFailure(
                    listOf(
                        violation(
                            Field.ProviderIdentifier,
                            FieldRule.TAKEN,
                        ),
                        violation(
                            Field.ProviderBaseUrl,
                            FieldRule.MALFORMED,
                        ),
                    )
                )
            )
        }
        showProviders()

        compose.onNodeWithContentDescription("New provider").performClick()
        compose.onNodeWithText("Google Generative AI").performClick()
        compose
            .onNodeWithText("Appended to the base URL. {model} is replaced with the model ID.")
            .performScrollTo()
            .assertIsDisplayed()
        val fields = compose.onAllNodes(hasSetTextAction())
        fields[0].performScrollTo().performTextInput("openai")
        fields[3].performScrollTo().performTextInput("api.example.com")
        compose.onNodeWithText("Create").performClick()

        compose.onNodeWithText("Provider ID is already taken").assertExists()
        compose.onNodeWithText("Base URL is not in a valid format").assertExists()
    }
}

private fun Provider.patched(req: UpdateProviderRequest): Provider =
    copy(
        apiFormat = req.apiFormat ?: apiFormat,
        name = req.name ?: name,
        baseUrl = req.baseUrl ?: baseUrl,
        apiKey = req.apiKey ?: apiKey,
        apiPath = req.apiPath ?: apiPath,
        enabled = req.enabled ?: enabled,
        models = req.models ?: models,
    )
