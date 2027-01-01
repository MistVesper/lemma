package io.github.mistvesper.lemma.ui.provider

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.samplePredefinedProvider
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.withFormats
import io.github.mistvesper.lemma.core.AddProviderEndpointRequest
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w360dp-h891dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ProviderListScreenTest {

    @get:Rule val compose = createComposeRule()

    private val api = FakeLemmaApi()
    private val opened = mutableListOf<String>()
    private val restoration = StateRestorationTester(compose)
    private val relay =
        sampleProvider("relay")
            .withFormats(ApiFormat.OPEN_AI_RESPONSES, ApiFormat.OPEN_AI_CHAT_COMPLETIONS)
            .let {
                it.copy(endpoints = listOf(it.endpoints[0].copy(enabled = false), it.endpoints[1]))
            }

    private fun showList(vararg providers: Provider) {
        api.onListProviders = { providers.toList() }
        val viewModel = ProviderViewModel(api)
        restoration.setContent {
            LemmaTheme {
                ProviderListScreen(viewModel, onBack = {}, onOpen = { opened += it }, onNew = {})
            }
        }
    }

    private fun row(text: String) = compose.onNode(hasText(text) and hasClickAction())

    private val expandable = SemanticsMatcher.keyIsDefined(SemanticsActions.Expand)
    private val collapsible = SemanticsMatcher.keyIsDefined(SemanticsActions.Collapse)

    @Test
    fun aProviderWithOneEndpointIsARowThatOpensIt() {
        showList(sampleProvider("proxy"))

        compose.onNode(hasText("proxy") and hasText("Enabled")).performClick()

        assertEquals(listOf("proxy:openai-chat-completions"), opened)
        compose.onNodeWithText("Chat Completions").assertDoesNotExist()
        compose.onNodeWithText("Add format").assertDoesNotExist()
    }

    @Test
    fun endpointsShowOnlyWhileTheirProviderIsExpanded() {
        showList(relay)
        compose.onNodeWithText("Responses").assertDoesNotExist()
        compose.onNodeWithText("Add format").assertDoesNotExist()
        compose.onNode(hasText("relay") and hasText("1/2")).assertIsDisplayed()

        compose
            .onNode(hasText("relay") and expandable)
            .performSemanticsAction(SemanticsActions.Expand)
        compose.onNode(hasText("Responses") and hasText("Disabled")).assertIsDisplayed()
        compose.onNodeWithText("1/2").assertDoesNotExist()
        compose.onNode(hasText("Chat Completions") and hasText("Enabled")).performClick()
        assertEquals(listOf("relay:openai-chat-completions"), opened)

        restoration.emulateSavedInstanceStateRestore()
        compose.onNodeWithText("Responses").assertIsDisplayed()
        compose.onNode(hasText("relay") and collapsible).performClick()
        compose.onNodeWithText("Responses").assertDoesNotExist()
        compose.onNode(hasText("relay") and hasText("1/2")).assertIsDisplayed()
    }

    @Test
    fun aCollapsedProviderWithoutAnEnabledEndpointShowsNoRatio() {
        showList(samplePredefinedProvider("deepseek", formats = TWO_FORMATS))

        compose.onNode(hasText("deepseek") and expandable).assertIsDisplayed()
        compose.onNodeWithText("0/2").assertDoesNotExist()

        compose.onNode(hasText("deepseek") and expandable).performClick()
        compose.onNodeWithText("Responses").assertIsDisplayed()
        compose.onNodeWithText("Add format").assertDoesNotExist()
    }

    @Test
    fun aFormatAddedFromTheListOpensItsPage() {
        api.onAddProviderEndpoint = { throw ServiceException(engineDisconnectedFailure()) }
        showList(relay)
        compose.onNodeWithText("relay").performClick()

        compose.onNodeWithText("Add format").performClick()
        compose.onNode(hasText("OpenAI Responses") and inSheet()).assertDoesNotExist()
        compose.onNodeWithText("Anthropic Messages").performClick()
        compose.onNodeWithText("Connection failed. Try again.").assertIsDisplayed()
        assertEquals(emptyList(), opened)

        val extended = relay.withFormats(*TWO_FORMATS.toTypedArray(), ApiFormat.ANTHROPIC_MESSAGES)
        api.onAddProviderEndpoint = { extended }
        compose.onNodeWithText("Anthropic Messages").performClick()

        compose.onNodeWithText("Google Generative AI").assertDoesNotExist()
        assertEquals(listOf("relay:anthropic-messages"), opened)
        assertEquals(
            Call(
                "addProviderEndpoint",
                AddProviderEndpointRequest(
                    "relay",
                    ApiFormat.ANTHROPIC_MESSAGES,
                    "https://api.example.com/v1",
                ),
            ),
            api.calls.last(),
        )
        compose.onNodeWithText("Anthropic").performScrollTo().assertIsDisplayed()
    }

    @Test
    fun aProviderWithEveryFormatOffersNoMore() {
        showList(relay.withFormats(*ApiFormat.entries.toTypedArray()))
        compose.onNodeWithText("relay").performClick()

        compose.onNodeWithText("Google").assertIsDisplayed()
        compose.onNodeWithText("Add format").assertDoesNotExist()
    }

    @Test
    @Config(qualifiers = "w320dp-h891dp", fontScale = 1.25f)
    fun aNarrowListKeepsEveryRowTappableAndItsStatusInView() {
        val name = "A provider with a very long display name"
        showList(relay.copy(name = name))
        val root = compose.onRoot().getBoundsInRoot()

        val ratio =
            compose
                .onNodeWithText("1/2", useUnmergedTree = true)
                .assertIsDisplayed()
                .getBoundsInRoot()
        val header = row(name).assertHeightIsAtLeast(48.dp).getBoundsInRoot()
        row(name).performClick()
        for (text in listOf("Responses", "Chat Completions", "Add format")) {
            val bounds = row(text).assertHeightIsAtLeast(48.dp).getBoundsInRoot()
            assertEquals(header.left to header.right, bounds.left to bounds.right, text)
        }
        assertTrue(header.left >= root.left && header.right <= root.right)
        val brandIndent =
            compose.onNode(hasText("Responses"), useUnmergedTree = true).getBoundsInRoot().left
        val title = compose.onNode(hasText(name), useUnmergedTree = true).getBoundsInRoot()
        assertEquals(title.left.value, brandIndent.value, absoluteTolerance = 1f)

        assertTrue(ratio.left >= title.left && ratio.right <= header.right)
    }

    private fun inSheet() = hasAnyAncestor(isDialog())

    private companion object {
        val TWO_FORMATS = listOf(ApiFormat.OPEN_AI_RESPONSES, ApiFormat.OPEN_AI_CHAT_COMPLETIONS)
    }
}
