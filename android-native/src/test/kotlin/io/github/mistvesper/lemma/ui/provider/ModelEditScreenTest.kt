package io.github.mistvesper.lemma.ui.provider

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CapabilityCatalogItem
import io.github.mistvesper.lemma.core.CapabilityKey
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.core.ParamSurface
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.ModelBrand
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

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
                vendors = emptyList(),
            ),
            CapabilityCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                key = "deepseek_web_search",
                surface = ParamSurface.WEB,
                wire = "enable_search",
                vendors = listOf("deepseek"),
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
                vendors = listOf("openai"),
                reasoning = true,
            ),
            ParamCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                template = ParamSpec("temperature", ParamDomain.FloatRange(0.0, 2.0, null)),
                surface = ParamSurface.PARAMS,
                wire = "temperature",
                group = "",
                step = 0.1,
                vendors = emptyList(),
                reasoning = false,
            ),
            ParamCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                template = ParamSpec("max_tokens", ParamDomain.IntRange(1L, null, null)),
                surface = ParamSurface.PARAMS,
                wire = "max_tokens",
                group = "",
                step = 1.0,
                vendors = listOf("legacy"),
                reasoning = false,
            ),
            ParamCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                template = ParamSpec("stop", ParamDomain.StringList(4)),
                surface = ParamSurface.PARAMS,
                wire = "stop",
                group = "",
                step = null,
                vendors = emptyList(),
                reasoning = false,
            ),
            ParamCatalogItem(
                apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                template = ParamSpec("stream", ParamDomain.Bool(true)),
                surface = ParamSurface.PARAMS,
                wire = "stream",
                group = "",
                step = null,
                vendors = emptyList(),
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
        compose.onNode(hasText("Parameters") and hasClickAction()).performClick()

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
        compose.onNode(hasText("Parameters") and hasClickAction()).performClick()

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
    fun parametersGroupByTheVendorOfTheModel() {
        assertEquals(ParameterScope.Standard, parameterScope(emptyList(), ModelBrand.OpenAi))
        assertEquals(
            ParameterScope.ModelVendor,
            parameterScope(listOf("openai", "kimi"), ModelBrand.Kimi),
        )
        assertEquals(ParameterScope.OtherVendors, parameterScope(listOf("openai"), null))
        assertEquals(ParameterScope.Generic, parameterScope(listOf("generic"), ModelBrand.Qwen))
        assertEquals(ParameterScope.Legacy, parameterScope(listOf("legacy"), ModelBrand.Qwen))
    }

    @Test
    fun nearestContextWindowStopSnapsLogarithmically() {
        assertEquals(0, nearestContextWindowStop(4096L))
        assertEquals(5, nearestContextWindowStop(131_072L))
        assertEquals(6, nearestContextWindowStop(200_000L))
        assertEquals(7, nearestContextWindowStop(1_048_576L))
        assertEquals(8, nearestContextWindowStop(2_097_152L))
        assertEquals(9, nearestContextWindowStop(4_194_304L))
    }
}
