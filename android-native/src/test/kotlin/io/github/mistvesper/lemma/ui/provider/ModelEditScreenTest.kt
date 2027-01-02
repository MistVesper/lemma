package io.github.mistvesper.lemma.ui.provider

import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertTouchHeightIsEqualTo
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CapabilityCatalogItem
import io.github.mistvesper.lemma.core.CapabilityKey
import io.github.mistvesper.lemma.core.ExtensionScope
import io.github.mistvesper.lemma.core.KnownVendor
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.core.ParamSurface
import io.github.mistvesper.lemma.surface.ResolvedVendor
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
class ModelEditScreenTest {

    @get:Rule val compose = createComposeRule()

    private val capabilityCatalog =
        listOf(
            CapabilityCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                key = "image_input",
                surface = ParamSurface.CAPABILITY,
                wire = "messages[].content[].image_url",
                scope = ExtensionScope.Standard,
            ),
            CapabilityCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                key = "deepseek_web_search",
                surface = ParamSurface.WEB,
                wire = "enable_search",
                scope = ExtensionScope.Vendors(listOf(KnownVendor.DEEPSEEK)),
            ),
            CapabilityCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                key = "developer_role",
                surface = ParamSurface.CAPABILITY,
                wire = "messages[0].role",
                scope = ExtensionScope.Vendors(listOf(KnownVendor.ANTHROPIC)),
            ),
        )

    private val paramCatalog =
        listOf(
            ParamCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                template =
                    ParamSpec(
                        "reasoning_effort",
                        ParamDomain.Enum(listOf("low", "medium", "high"), "medium"),
                    ),
                surface = ParamSurface.PILL,
                wire = "reasoning_effort",
                group = "reasoning",
                step = null,
                scope = ExtensionScope.Vendors(listOf(KnownVendor.DEEPSEEK, KnownVendor.OPENAI)),
                reasoning = true,
            ),
            ParamCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                template = ParamSpec("temperature", ParamDomain.FloatRange(0.0, 2.0, null)),
                surface = ParamSurface.PARAMS,
                wire = "temperature",
                group = "",
                step = 0.1,
                scope = ExtensionScope.Standard,
                reasoning = false,
            ),
            ParamCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                template = ParamSpec("max_tokens", ParamDomain.IntRange(1L, null, null)),
                surface = ParamSurface.PARAMS,
                wire = "max_tokens",
                group = "",
                step = 1.0,
                scope = ExtensionScope.Legacy,
                reasoning = false,
            ),
            ParamCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                template = ParamSpec("stop", ParamDomain.StringList(4)),
                surface = ParamSurface.PARAMS,
                wire = "stop",
                group = "",
                step = null,
                scope = ExtensionScope.Standard,
                reasoning = false,
            ),
            ParamCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                template = ParamSpec("stream", ParamDomain.Bool(true)),
                surface = ParamSurface.PARAMS,
                wire = "stream",
                group = "",
                step = null,
                scope = ExtensionScope.Standard,
                reasoning = false,
            ),
        )

    private var saved: Model? = null

    private fun showEditor(model: Model) {
        compose.setContent {
            LemmaTheme {
                ModelEditScreen(
                    model = model,
                    apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                    baseUrl = "https://api.example.com/v1",
                    capabilityCatalog = capabilityCatalog,
                    paramCatalog = paramCatalog,
                    onSave = { saved = it },
                    onCancel = {},
                )
            }
        }
    }

    private fun save(): Model {
        compose.onNodeWithText("Save").performClick()
        return requireNotNull(saved)
    }

    private fun inSheet(text: String) = compose.onNode(hasText(text) and hasAnyAncestor(isDialog()))

    private fun inSheetHeading(text: String) =
        compose.onNode(hasText(text) and isHeading() and hasAnyAncestor(isDialog()))

    /** The bounds of the first tag in the sheet named [text]. */
    private fun inSheetBadge(text: String) =
        compose
            .onAllNodes(hasText(text) and hasAnyAncestor(isDialog()), useUnmergedTree = true)
            .onFirst()
            .getBoundsInRoot()

    private fun openTab(name: String) {
        compose.onNode(hasText(name) and hasClickAction()).performClick()
    }

    private fun openParameter(name: String) {
        compose.onNode(hasText(name) and hasClickAction()).performClick()
    }

    @Test
    fun editsMetadataAndCapabilitiesAndSavesATrimmedName() {
        showEditor(sampleModel("gpt-5").copy(name = "GPT-5", vendor = "custom-vendor"))

        compose.onNodeWithContentDescription("Vendor: custom-vendor").assertIsDisplayed()
        compose.onNode(hasText("GPT-5") and hasSetTextAction()).performTextReplacement("   ")
        compose
            .onNode(hasText("Image input") and isToggleable())
            .performScrollTo()
            .assertIsOff()
            .performClick()
            .assertIsOn()

        val result = save()
        assertEquals("gpt-5", result.name)
        assertEquals(
            listOf(
                CapabilityKey.TOOLS,
                CapabilityKey.STREAM_INCLUDE_USAGE,
                CapabilityKey.IMAGE_INPUT,
            ),
            result.capabilities,
        )
    }

    @Test
    fun anUndeclaredVendorNamesTheOneFoundFromTheModelId() {
        showEditor(sampleModel("gpt-5").copy(vendor = ""))

        compose.onNodeWithContentDescription("Vendor: Auto-detect · OpenAI").assertIsDisplayed()
    }

    @Test
    fun addsParametersFromTheLibraryAndRemovesOneFromItsDetails() {
        showEditor(sampleModel("gpt-5"))
        openTab("Parameters")

        compose.onNodeWithText("Add parameter").performClick()
        inSheet("Streaming").assertDoesNotExist()
        compose
            .onNode(hasSetTextAction() and hasAnyAncestor(isDialog()))
            .performTextInput("enable_search")
        inSheet("Reasoning effort").assertDoesNotExist()
        inSheet("DeepSeek web search").performClick()
        inSheet("Enabled").assertIsDisplayed()
        inSheet("Done").performClick()

        openParameter("Streaming")
        inSheet("Remove parameter").performClick()

        val result = save()
        assertTrue(CapabilityKey.DEEPSEEK_WEB_SEARCH in result.capabilities)
        assertFalse(result.params.any { it.key == "stream" })
    }

    @Test
    fun picksADefaultAndDropsAnOptionInTheParameterDetails() {
        showEditor(sampleModel("gpt-5").copy(params = listOf(paramCatalog[0].template)))
        openTab("Parameters")

        openParameter("Reasoning effort")
        inSheet("Custom options").assertIsDisplayed()
        compose.onNodeWithContentDescription("Remove medium").performScrollTo().performClick()
        inSheet("high").performScrollTo().performClick()

        compose.onNode(isDialog()).assertDoesNotExist()
        assertEquals(
            listOf(ParamSpec("reasoning_effort", ParamDomain.Enum(listOf("low", "high"), "high"))),
            save().params,
        )
    }

    @Test
    @Config(qualifiers = NARROW_SCREEN)
    fun theLibrarySplitsIntoTwoZonesAndFindsParametersByScopeName() {
        showEditor(sampleModel("gpt-5").copy(params = emptyList(), capabilities = emptyList()))
        openTab("Parameters")
        compose.onNodeWithText("Add parameter").performClick()

        assertTrue(inSheetBadge("OpenAI").left < inSheetBadge("DeepSeek").left)
        compose.onNode(hasScrollToNodeAction()).performScrollToNode(hasText("Max tokens"))
        val divider = compose.onNodeWithTag(ZONE_DIVIDER).getBoundsInRoot()
        val firstBelow = inSheet("DeepSeek web search").getBoundsInRoot()
        assertTrue(inSheet("Streaming").getBoundsInRoot().bottom <= divider.top)
        assertTrue(divider.bottom <= firstBelow.top)
        assertTrue(firstBelow.bottom <= inSheet("Max tokens").getBoundsInRoot().top)

        val search = compose.onNode(hasSetTextAction() and hasAnyAncestor(isDialog()))
        search.performTextInput("Legacy")
        inSheet("Max tokens").assertIsDisplayed()
        inSheet("Reasoning effort").assertDoesNotExist()
        compose.onNodeWithTag(ZONE_DIVIDER).assertDoesNotExist()
        compose.onNodeWithContentDescription("Clear search").performClick()
        inSheet("Reasoning effort").assertIsDisplayed()
        search.performTextInput("Claude")
        inSheet("Developer role").assertIsDisplayed()
        search.performTextReplacement("zzz")
        inSheet("No matching parameters").assertIsDisplayed()

        val done = inSheet("Done")
        done.assertTouchHeightIsEqualTo(48.dp).assertHeightIsEqualTo(36.dp)
        val title = inSheetHeading("Add parameter").getBoundsInRoot()
        val button = done.getBoundsInRoot()
        assertTrue(button.top < title.bottom && button.left >= title.right, "$title $button")
        assertTrue(button.right <= 360.dp, "$button")
        done.performClick()
        compose.onNode(isDialog()).assertDoesNotExist()
    }

    @Test
    fun theLibrarySaysWhenEveryParameterIsEnabled() {
        showEditor(
            sampleModel("gpt-5")
                .copy(
                    params = paramCatalog.map { it.template },
                    capabilities =
                        listOf(CapabilityKey.DEEPSEEK_WEB_SEARCH, CapabilityKey.DEVELOPER_ROLE),
                )
        )
        openTab("Parameters")
        compose.onNodeWithText("Add parameter").performClick()

        inSheet("All parameters enabled").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = NARROW_SCREEN)
    fun theDetailsCommitATypedDefaultOnDoneAndFitANarrowScreen() {
        showEditor(sampleModel("gpt-5").copy(params = listOf(paramCatalog[2].template)))
        openTab("Parameters")
        openParameter("Max tokens")

        val fields = compose.onAllNodes(hasSetTextAction() and hasAnyAncestor(isDialog()))
        fields[0].performTextInput("4096")
        fields[0].assert(hasText("4096"))
        assertTrue(
            inSheet("Default").getBoundsInRoot().top < inSheet("Upper limit").getBoundsInRoot().top
        )
        for (button in listOf("Remove parameter", "Done")) {
            val bounds = inSheet(button).assertIsDisplayed().getBoundsInRoot()
            assertTrue(bounds.left >= 0.dp && bounds.right <= 360.dp, "$button $bounds")
        }
        inSheet("Done").performClick()
        compose.onNodeWithText("4096").assertIsDisplayed()

        assertEquals(
            listOf(ParamSpec("max_tokens", ParamDomain.IntRange(1L, null, 4096L))),
            save().params,
        )
    }

    @Test
    fun aParameterRemovedWhileItsFieldHasADraftStaysRemoved() {
        showEditor(sampleModel("gpt-5").copy(params = listOf(paramCatalog[2].template)))
        openTab("Parameters")
        openParameter("Max tokens")

        compose
            .onAllNodes(hasSetTextAction() and hasAnyAncestor(isDialog()))[0]
            .performTextInput("4096")
        inSheet("Remove parameter").performClick()

        assertEquals(emptyList(), save().params)
    }

    @Test
    fun savingCommitsTheContextWindowBeingTyped() {
        showEditor(sampleModel("gpt-5").copy(contextWindow = null))

        compose.onNodeWithText("Unknown").assertExists()
        val window =
            compose.onNode(
                hasSetTextAction() and hasAnyAncestor(hasContentDescription("Context window"))
            )
        window.performTextInput("400000")

        assertEquals(400_000L, save().contextWindow)
        window.performTextReplacement("0")
        assertEquals(1L, save().contextWindow)
    }

    @Test
    fun parametersGroupByTheVendorOfTheModel() {
        val vendors = ExtensionScope.Vendors(listOf(KnownVendor.OPENAI, KnownVendor.KIMI))
        val kimi = ResolvedVendor.Known(KnownVendor.KIMI)
        assertEquals(ParameterScope.ModelVendor, parameterScope(vendors, kimi))
        assertEquals(
            ParameterScope.OtherVendors,
            parameterScope(vendors, ResolvedVendor.Known(KnownVendor.QWEN)),
        )
        assertEquals(
            ParameterScope.OtherVendors,
            parameterScope(vendors, ResolvedVendor.Custom("kimi-fork")),
        )
        assertEquals(ParameterScope.OtherVendors, parameterScope(vendors, null))
        assertEquals(ParameterScope.Standard, parameterScope(ExtensionScope.Standard, kimi))
        assertEquals(ParameterScope.Generic, parameterScope(ExtensionScope.Generic, kimi))
        assertEquals(ParameterScope.Legacy, parameterScope(ExtensionScope.Legacy, kimi))
    }

    @Test
    fun contextWindowsStandBetweenStopsOnALogarithmicScale() {
        assertEquals(0f, contextWindowPosition(1L))
        assertEquals(0f, contextWindowPosition(4096L))
        assertEquals(0.5f, contextWindowPosition(5793L), 0.001f)
        assertEquals(5f, contextWindowPosition(131_072L))
        assertEquals(6f, contextWindowPosition(200_000L))
        assertEquals(6.418f, contextWindowPosition(400_000L), 0.001f)
        assertEquals(9f, contextWindowPosition(4_194_304L))
        assertEquals(9f, contextWindowPosition(9_000_000L))
    }

    private companion object {
        const val NARROW_SCREEN = "w360dp-h891dp"
    }
}
