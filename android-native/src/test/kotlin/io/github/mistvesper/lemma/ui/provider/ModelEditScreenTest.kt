package io.github.mistvesper.lemma.ui.provider

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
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

    @Test
    fun togglesCapabilitiesMountsAndUnmountsFeaturesAndSavesTrimmedName() {
        var saved: Model? = null
        val initial = sampleModel("gpt-5").copy(name = "GPT-5", vendor = "custom-vendor")
        compose.setContent {
            LemmaTheme {
                ModelEditScreen(
                    model = initial,
                    apiFormat = ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                    capabilityCatalog = capabilityCatalog,
                    paramCatalog = paramCatalog,
                    onSave = { saved = it },
                    onCancel = {},
                )
            }
        }

        compose.onNodeWithContentDescription("Vendor: custom-vendor").assertIsDisplayed()
        compose.onNodeWithText("GPT-5").performTextReplacement("   ")

        compose
            .onNodeWithContentDescription("Image input")
            .performScrollTo()
            .assertIsOff()
            .performClick()
            .assertIsOn()
        compose
            .onNodeWithContentDescription("Add DeepSeek web search")
            .performScrollTo()
            .performClick()
        compose
            .onNodeWithContentDescription("Add Reasoning effort")
            .performScrollTo()
            .performClick()
        compose.onNodeWithText("Allowed values").performScrollTo().assertIsDisplayed()
        compose.onNodeWithContentDescription("Remove Streaming").performScrollTo().performClick()

        compose.onNodeWithText("Save").performClick()

        val result = requireNotNull(saved)
        assertEquals("gpt-5", result.name)
        assertEquals(
            listOf(
                CapabilityKey.TOOLS,
                CapabilityKey.STREAM_INCLUDE_USAGE,
                CapabilityKey.IMAGE_INPUT,
                CapabilityKey.DEEPSEEK_WEB_SEARCH,
            ),
            result.capabilities,
        )
        assertTrue(result.params.any { it.key == "reasoning_effort" })
        assertFalse(result.params.any { it.key == "stream" })
    }

    @Test
    fun nearestContextWindowStopSnapsLogarithmically() {
        assertEquals(0, nearestContextWindowStop(4096L))
        assertEquals(5, nearestContextWindowStop(131_072L))
        assertEquals(6, nearestContextWindowStop(200_000L))
        assertEquals(7, nearestContextWindowStop(1_048_576L))
        assertEquals(8, nearestContextWindowStop(2_097_152L))
    }
}
