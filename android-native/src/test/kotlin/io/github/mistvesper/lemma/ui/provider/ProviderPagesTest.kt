package io.github.mistvesper.lemma.ui.provider

import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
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
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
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
import io.github.mistvesper.lemma.client.applied
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
import io.github.mistvesper.lemma.client.sampleEndpoint
import io.github.mistvesper.lemma.client.sampleEndpointId
import io.github.mistvesper.lemma.client.samplePredefinedProvider
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.client.withEndpoints
import io.github.mistvesper.lemma.client.withFormats
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
class ProviderPagesTest {

    @get:Rule val compose = createComposeRule()

    private val stored = mutableListOf<Provider>()
    private val api =
        FakeLemmaApi().apply {
            onListProviders = { stored.toList() }
            onCreateProvider = { req ->
                sampleProvider(req.id, name = req.name)
                    .withEndpoints {
                        copy(
                            id = sampleEndpointId(req.id, req.apiFormat),
                            apiFormat = req.apiFormat,
                            baseUrl = req.baseUrl,
                            apiPath = req.apiPath,
                            apiKey = req.apiKey,
                            models = req.models,
                        )
                    }
                    .also { stored += it }
            }
            onUpdateProvider = { req ->
                change(req.id) { copy(name = req.name.ifEmpty { id }, resettable = builtin) }
            }
            onUpdateProviderEndpoint = { req ->
                change(req.endpointId.substringBefore(':')) {
                    applied(req).copy(resettable = builtin)
                }
            }
            onAddProviderEndpoint = { req ->
                val endpoint =
                    sampleEndpoint(
                            req.providerId,
                            apiFormat = req.apiFormat,
                            enabled = false,
                            apiKey = "",
                        )
                        .copy(baseUrl = req.baseUrl)
                change(req.providerId) {
                    copy(endpoints = (endpoints + endpoint).sortedBy { it.apiFormat })
                }
            }
            onRemoveProviderEndpoint = { id ->
                change(id.substringBefore(':')) {
                    copy(endpoints = endpoints.filterNot { it.id == id })
                }
            }
            onDeleteProvider = { id -> stored.removeAll { it.id == id } }
        }

    private lateinit var navController: NavHostController

    private fun change(id: String, update: Provider.() -> Provider): Provider {
        val index = stored.indexOfFirst { it.id == id }
        return stored[index].update().also { stored[index] = it }
    }

    private fun showProviders() {
        compose.setContent {
            navController = rememberNavController()
            LemmaTheme {
                NavHost(navController = navController, startDestination = ProviderGraph) {
                    providerGraph(navController, api)
                }
            }
        }
    }

    private fun openStoredProvider(vararg models: String) {
        stored += sampleProvider("p1", *models)
        showProviders()
        compose.onNodeWithText("p1").performClick()
    }

    private fun openMenu() {
        compose.onNodeWithContentDescription("More actions").performClick()
    }

    private fun inMenu(text: String) = compose.onNode(hasText(text) and hasAnyAncestor(isPopup()))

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
        assertEquals("sk-test", stored.single().endpoints.single().apiKey)

        compose
            .onNode(hasText("https://api.example.com/v1") and hasSetTextAction())
            .performScrollTo()
            .performTextReplacement("https://proxy.example.com/v1")
        val update = api.onUpdateProviderEndpoint
        api.onUpdateProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
        compose.waitForIdle()
        Espresso.pressBack()
        compose.onNodeWithText("Keep editing").performClick()
        compose.onNodeWithText("Save failed").assertIsDisplayed()
        Espresso.pressBack()
        compose.onNodeWithText("Discard").performClick()
        api.onUpdateProviderEndpoint = update

        compose.onNodeWithText("Custom").assertIsDisplayed()
        assertEquals("https://api.example.com/v1", stored.single().endpoints.single().baseUrl)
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
        assertEquals("https://proxy.example.com/v1", stored.single().endpoints.single().baseUrl)
    }

    @Test
    fun theConnectionSavesOnDoneAndOnceTheFocusLeavesItsFields() {
        openStoredProvider("gpt-4o")
        fun field(text: String) = compose.onNode(hasText(text) and hasSetTextAction())

        field("https://api.example.com/v1")
            .performScrollTo()
            .performTextReplacement("https://a.dev")
        field("https://a.dev").performImeAction()
        assertEquals("https://a.dev", stored.single().endpoints.single().baseUrl)
        compose.onNodeWithText("Saved").assertIsDisplayed()

        field("https://a.dev").performTextReplacement("https://b.dev")
        compose.onAllNodes(hasSetTextAction())[0].performScrollTo().performClick()
        assertEquals("https://a.dev", stored.single().endpoints.single().baseUrl)
        compose.onNodeWithContentDescription("Add model").performScrollTo().performClick()
        compose.waitForIdle()
        assertEquals("https://b.dev", stored.single().endpoints.single().baseUrl)
    }

    @Test
    fun theRenameDialogClosesOnceTheServiceAccepts() {
        openStoredProvider("gpt-4o")
        val update = api.onUpdateProvider
        api.onUpdateProvider = { throw ServiceException(engineDisconnectedFailure()) }

        compose.onNodeWithContentDescription("More actions").performClick()
        compose.onNodeWithText("Rename provider").performClick()
        inDialog(hasText("p1") and hasSetTextAction() and isEnabled())
            .performTextReplacement("Work")
        inDialog(hasText("Save")).performClick()
        inDialog(hasText("Connection failed. Try again.")).assertIsDisplayed()
        api.onUpdateProvider = update
        inDialog(hasText("Save")).performClick()

        compose.onNode(isDialog()).assertDoesNotExist()
        compose.onNodeWithText("Work").assertIsDisplayed()
        compose.onNodeWithContentDescription("More actions").performClick()
        compose.onNodeWithText("Rename provider").performClick()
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
        assertEquals(
            listOf("gpt-4o", "o3"),
            stored.single().endpoints.single().models.map { it.id },
        )

        compose.onAllNodesWithContentDescription("Remove model")[0].performScrollTo().performClick()
        inDialog(hasText("Remove gpt-4o?")).assertIsDisplayed()
        inDialog(hasText("Cancel")).performClick()
        assertEquals(
            listOf("gpt-4o", "o3"),
            stored.single().endpoints.single().models.map { it.id },
        )
        compose.onAllNodesWithContentDescription("Remove model")[0].performScrollTo().performClick()
        inDialog(hasText("Remove model")).performClick()
        assertEquals(listOf("o3"), stored.single().endpoints.single().models.map { it.id })
        compose.onNodeWithContentDescription("Add model").performScrollTo().performClick()
        compose.onAllNodes(hasSetTextAction()).onLast().performTextInput("custom")
        compose.onAllNodesWithContentDescription("Add model")[1].performScrollTo().performClick()
        compose.onNodeWithContentDescription("Add model").performScrollTo().performClick()
        compose.onNodeWithContentDescription("Cancel").performScrollTo().performClick()

        compose.onNodeWithContentDescription("Cancel").assertDoesNotExist()
        assertEquals(
            listOf("custom", "o3"),
            stored.single().endpoints.single().models.map { it.id },
        )
    }

    @Test
    fun aModelSwitchPersistsThroughUpdate() {
        openStoredProvider("gpt-4o")

        compose.onNodeWithContentDescription("Enable gpt-4o").performScrollTo().performClick()

        assertFalse(stored.single().endpoints.single().models.single().enabled)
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

        api.onUpdateProviderEndpoint = { throw ServiceException(requestTimeoutFailure()) }
        api.calls.clear()
        compose
            .onNode(hasText("https://api.example.com/v1") and hasSetTextAction())
            .performScrollTo()
            .performTextReplacement("https://proxy.example.com/v1")
        compose.onNodeWithText("Check").performScrollTo().performClick()
        assertEquals(listOf("updateProviderEndpoint"), api.calls.map { it.name })

        compose.onNodeWithText("Save failed").performClick()
        compose.onNodeWithText("The request timed out. Try again.").assertIsDisplayed()
        compose.onNodeWithText("Revert changes").performClick()
        compose.onNodeWithText("Save failed").assertDoesNotExist()
        compose.onNode(hasText("https://api.example.com/v1") and hasSetTextAction()).assertExists()
    }

    @Test
    fun aBuiltInEndpointHasEveryFieldAndIsResetToItsPreset() {
        val preset = samplePredefinedProvider("deepseek", "deepseek-flash")
        stored += preset
        api.onResetProvider = { change(it) { preset } }
        showProviders()
        compose.onNodeWithText("Predefined").assertIsDisplayed()
        compose.onNodeWithText("deepseek").performClick()

        compose.onNodeWithText("Anthropic Messages").assertIsDisplayed()
        compose.onNodeWithText("deepseek:anthropic-messages").assertIsDisplayed()
        compose.onNodeWithText("Add an API key to enable this provider").assertIsDisplayed()
        openMenu()
        inMenu("Rename provider").assertIsDisplayed()
        for (absent in listOf("Add format", "Reset", "Remove format", "Delete provider")) {
            inMenu(absent).assertDoesNotExist()
        }
        Espresso.pressBack()

        compose.onAllNodes(hasSetTextAction())[0].performTextInput("sk-draft")
        compose.onNodeWithText("Add an API key to enable this provider").assertDoesNotExist()
        compose.onNode(hasText("Enable provider") and isToggleable()).performClick()
        compose
            .onAllNodes(hasSetTextAction())[1]
            .performScrollTo()
            .performTextInput("https://proxy.example.com")
        compose.onNodeWithContentDescription("Remove model").performScrollTo().performClick()
        inDialog(hasText("Remove model")).performClick()
        val changed = stored.single().endpoints.single()
        assertEquals("sk-draft" to true, changed.apiKey to changed.enabled)
        assertEquals("https://proxy.example.com", changed.baseUrl)
        assertEquals(emptyList(), changed.models)

        openMenu()
        inMenu("Reset").performClick()
        inDialog(hasText("Reset provider?")).assertIsDisplayed()
        inDialog(hasText("Reset")).performClick()

        assertEquals(preset, stored.single())
        compose.onNodeWithText("Add an API key to enable this provider").assertExists()
        compose.onNodeWithContentDescription("Remove model").assertExists()
        compose.onNodeWithText("https://proxy.example.com").assertDoesNotExist()
    }

    @Test
    fun aFormatIsAddedOverTheStoredBaseUrlAndRemovedAgain() {
        openStoredProvider("gpt-4o")
        openMenu()
        inMenu("Remove format").assertDoesNotExist()
        Espresso.pressBack()
        compose
            .onNode(hasText("https://api.example.com/v1") and hasSetTextAction())
            .performScrollTo()
            .performTextReplacement("https://proxy.example.com/v1")

        openMenu()
        inMenu("Add format").performClick()
        compose.onNodeWithText("Anthropic Messages").performClick()

        compose.onNodeWithText("p1:anthropic-messages").assertIsDisplayed()
        assertEquals(
            listOf("https://proxy.example.com/v1", "https://proxy.example.com/v1"),
            stored.single().endpoints.map { it.baseUrl },
        )
        Espresso.pressBack()
        compose.onNodeWithText("p1").performClick()
        compose.onNode(hasText("Anthropic") and hasText("Disabled")).performClick()

        openMenu()
        inMenu("Remove format").performClick()
        inDialog(hasText("Remove Anthropic Messages?")).assertIsDisplayed()
        inDialog(hasText("Remove format")).performClick()

        compose.onNodeWithText("Custom").assertIsDisplayed()
        compose.onNodeWithText("Anthropic").assertDoesNotExist()
        assertEquals(listOf(sampleEndpointId("p1")), stored.single().endpoints.map { it.id })
    }

    @Test
    fun aProviderWithEveryFormatOffersNoMore() {
        stored += sampleProvider("p1").withFormats(*ApiFormat.entries.toTypedArray())
        showProviders()
        compose.onNodeWithText("p1").performClick()
        compose.onNodeWithText("Google").performClick()

        openMenu()

        inMenu("Add format").assertDoesNotExist()
        inMenu("Remove format").assertIsDisplayed()
        inMenu("Delete provider").assertIsDisplayed()
    }

    @Test
    fun theListKeepsItsExpandedProvidersWhileAPageIsOpen() {
        stored += sampleProvider("p1")
        stored += sampleProvider("p2").withFormats(*ApiFormat.entries.toTypedArray())
        showProviders()
        compose.onNodeWithText("p2").performScrollTo().performClick()
        compose.onNodeWithText("p1").performClick()
        compose.onNodeWithText("p1:openai-chat-completions").assertIsDisplayed()

        Espresso.pressBack()

        compose.onNodeWithText("Custom").assertIsDisplayed()
        compose.onNodeWithText("Google").assertExists()
    }

    @Test
    @Config(qualifiers = "w320dp-h640dp", fontScale = 1.25f)
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun aNarrowTopBarFitsTheNameTheFormatAndTheMenu() {
        val name = "A provider with a very long display name"
        stored += sampleProvider("p1", name = name)
        showProviders()
        compose.onNodeWithText(name).performClick()

        val back = compose.onNodeWithContentDescription("Back").getBoundsInRoot()
        val title = compose.onNodeWithText(name).assertIsDisplayed().getBoundsInRoot()
        val subtitle =
            compose.onNodeWithText("OpenAI Chat Completions").assertIsDisplayed().getBoundsInRoot()
        val menu = compose.onNodeWithContentDescription("More actions").getBoundsInRoot()
        assertEquals(title.left, subtitle.left)
        assertTrue(title.bottom <= subtitle.top)
        assertTrue(back.right <= title.left && title.right <= menu.left)
        assertTrue(menu.right <= compose.onRoot().getBoundsInRoot().right)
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

        compose.runOnUiThread {
            navController.navigate(ProviderDetailRoute("gone:openai-responses"))
        }
        compose.onNodeWithText("AI providers").assertIsDisplayed()
        compose.onNode(hasProgressBarRangeInfo(ProgressBarRangeInfo.Indeterminate)).assertExists()
        providers.complete(emptyList())

        compose.onNodeWithText("No providers yet").assertIsDisplayed()
    }

    @Test
    fun aProviderPageLeavesWhenTheListFailsToLoad() {
        api.onListProviders = { throw ServiceException(engineDisconnectedFailure()) }
        showProviders()
        compose.runOnUiThread {
            navController.navigate(ProviderDetailRoute("gone:openai-responses"))
        }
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
