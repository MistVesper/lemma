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
    "API format requests use; each format keeps its own base URL, paths, and models while sharing the API key."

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
    fun aCreatedProviderOpensAndUnsavedChangesAskBeforeLeaving() {
        showProviders()

        compose.onNodeWithText("No providers yet.").assertIsDisplayed()
        compose.onNodeWithContentDescription("New provider").performClick()
        val fields = compose.onAllNodes(hasSetTextAction())
        fields[0].performTextInput("my-proxy")
        fields[2].performTextInput("sk-test")
        fields[3].performTextInput("https://api.example.com/v1")
        compose.onNodeWithText("Save").performClick()

        compose.onNodeWithText("my-proxy").assertIsDisplayed()
        compose.onNodeWithText("Enable provider").assertIsDisplayed()
        assertEquals("sk-test", stored.single().apiKey)
        compose
            .onNodeWithText("Authentication key for requests to the provider.")
            .assertIsDisplayed()

        compose
            .onNode(hasText("https://api.example.com/v1") and hasSetTextAction())
            .performScrollTo()
            .performTextReplacement("https://proxy.example.com/v1")
        compose.onNodeWithText("You have unsaved changes.").assertIsDisplayed()
        Espresso.pressBack()
        compose.onNodeWithText("Keep editing").performClick()
        compose.onNodeWithText("You have unsaved changes.").assertIsDisplayed()
        Espresso.pressBack()
        compose.onNodeWithText("Discard").performClick()

        compose.onNodeWithText("Custom").assertIsDisplayed()
        assertEquals("https://api.example.com/v1", stored.single().baseUrl)
        compose.onNodeWithText("my-proxy").performClick()
        compose.onNodeWithContentDescription("More actions").performClick()
        compose.onNodeWithText("Delete provider").performClick()
        compose.onNodeWithText("Delete").performClick()

        compose.onNodeWithText("No providers yet.").assertIsDisplayed()
        assertEquals(emptyList(), stored)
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
        inDialog(hasText("Connection failed, try again")).assertIsDisplayed()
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

        compose.onNodeWithText("Fetch model list").performScrollTo().performClick()
        inDialog(hasSetTextAction()).performTextInput("zzz")
        inDialog(hasText("No models match the current filter.")).assertIsDisplayed()
        inDialog(hasSetTextAction()).performTextReplacement("")
        inDialog(hasText("Select all")).performClick()
        inDialog(hasText("Add 2 models")).assertIsDisplayed()
        inDialog(hasText("Select all")).performClick()
        inDialog(hasText("o4-mini")).performClick()
        inDialog(hasText("o4-mini")).performClick()
        inDialog(hasText("o3")).performClick()
        inDialog(hasText("Add 1 model")).performClick()
        compose.onNodeWithText("Fetch model list").performClick()
        inDialog(hasContentDescription("Back")).performClick()
        compose.onNode(isDialog()).assertDoesNotExist()
        assertEquals(listOf("gpt-4o", "o3"), stored.single().models.map { it.id })

        compose.onAllNodesWithContentDescription("Remove model")[0].performScrollTo().performClick()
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
        compose
            .onNode(hasText("https://api.example.com/v1") and hasSetTextAction())
            .performScrollTo()
            .performTextReplacement("https://proxy.example.com/v1")
        compose.onNodeWithText("Check").performScrollTo().assertIsNotEnabled()
        compose.onNodeWithText("Fetch model list").performScrollTo().assertIsNotEnabled()
        compose.onNodeWithText("Save").performClick()
        compose.onNodeWithText("The request timed out, try again").assertExists()
    }

    @Test
    fun predefinedDetailsGateEnablingAndLimitDefaultFormats() {
        stored += samplePredefinedProvider("deepseek", "deepseek-flash", "deepseek-v4-pro")
        showProviders()
        compose.onNodeWithText("Predefined").assertIsDisplayed()
        compose.onNodeWithText("deepseek").performClick()

        compose.onNodeWithText("Save an API key before enabling this provider.").assertIsDisplayed()
        compose.onNodeWithContentDescription("More actions").assertDoesNotExist()
        compose.onNodeWithText("Models and their features ship with Lemma.").performScrollTo()

        compose.onAllNodes(hasSetTextAction())[0].performTextInput("sk-draft")
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithText("Keep editing").performClick()
        compose.onNodeWithContentDescription("Back").performClick()
        compose.onNodeWithText("Discard").performClick()
        compose.onNodeWithText("Predefined").assertIsDisplayed()
        assertEquals("", stored.single().apiKey)

        compose.onNodeWithText("deepseek").performClick()
        compose.onAllNodes(hasSetTextAction())[0].performTextInput("sk-deepseek")
        compose.onNodeWithText("Save").performClick()
        assertEquals("sk-deepseek", stored.single().apiKey)
        compose
            .onAllNodes(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Switch))[0]
            .performClick()
        assertEquals(true, stored.single().enabled)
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

        compose.onNodeWithText("Connection failed, try again").assertIsDisplayed()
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
        compose.onNodeWithText("AI Providers").assertIsDisplayed()
        compose.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).assertExists()
        providers.complete(emptyList())

        compose.onNodeWithText("No providers yet.").assertIsDisplayed()
    }

    @Test
    fun aProviderPageLeavesWhenTheListFailsToLoad() {
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        showProviders()
        compose.runOnUiThread { navController.navigate(ProviderDetailRoute("gone")) }
        compose.onNodeWithText("Connection failed, try again").assertIsDisplayed()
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
            .onNodeWithText(
                "Path appended to the base URL; leave blank for the default. {model} is replaced by the model ID."
            )
            .performScrollTo()
            .assertIsDisplayed()
        val fields = compose.onAllNodes(hasSetTextAction())
        fields[0].performScrollTo().performTextInput("openai")
        fields[3].performScrollTo().performTextInput("api.example.com")
        compose.onNodeWithText("Save").performClick()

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
