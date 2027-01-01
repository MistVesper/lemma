package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.NativeGraphicsRule
import io.github.mistvesper.lemma.theme.DarkLemmaColorScheme
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.LightLemmaColorScheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ModelBrandIconTest {

    @get:Rule(order = 0) val nativeGraphics = NativeGraphicsRule()
    @get:Rule(order = 1) val compose = createComposeRule()

    @Test
    fun aModelTakesTheBrandOfItsVendorThenOfItsIdAndThenOfItsEndpoint() {
        val brands =
            mapOf(
                ("anthropic" to "claude-opus-5") to ModelBrand.Claude,
                ("deepseek" to "gpt-oss") to ModelBrand.DeepSeek,
                ("glm" to "x") to ModelBrand.Zhipu,
                ("" to "Claude-Sonnet-5") to ModelBrand.Claude,
                ("" to "gemini-2.5-flash") to ModelBrand.Gemini,
                ("" to "deepseek-chat") to ModelBrand.DeepSeek,
                ("" to "zhipu/glm-4.6") to ModelBrand.Zhipu,
                ("" to "z-ai/glm-5") to ModelBrand.Zhipu,
                ("" to "accounts/fireworks/models/qwen3-235b") to ModelBrand.Qwen,
                ("" to "relay/o3-mini") to ModelBrand.OpenAi,
                ("" to "moonshot-v1-8k") to ModelBrand.Kimi,
                ("" to "qwen3-max") to ModelBrand.Qwen,
                ("" to "gpt-5.4") to ModelBrand.OpenAi,
                ("" to "o3-mini") to ModelBrand.OpenAi,
                ("" to "custom-1") to ModelBrand.Claude,
            )

        assertEquals(
            brands,
            brands.mapValues { (model) ->
                modelBrand(model.first, model.second, "https://api.anthropic.com")
            },
        )
    }

    @Test
    fun anUnnamedModelTakesTheBrandOfAnOfficialHostOnly() {
        val brands =
            mapOf(
                "https://api.openai.com/v1" to ModelBrand.OpenAi,
                "https://api.anthropic.com" to ModelBrand.Claude,
                "https://generativelanguage.googleapis.com" to ModelBrand.Gemini,
                "https://api.deepseek.com/v1" to ModelBrand.DeepSeek,
                "https://open.bigmodel.cn/api/paas/v4" to ModelBrand.Zhipu,
                "https://api.z.ai/api/paas/v4" to ModelBrand.Zhipu,
                "https://api.moonshot.cn/v1" to ModelBrand.Kimi,
                "https://api.moonshot.ai/v1" to ModelBrand.Kimi,
                "https://dashscope.aliyuncs.com/compatible-mode/v1" to ModelBrand.Qwen,
                "https://dashscope-intl.aliyuncs.com/compatible-mode/v1" to ModelBrand.Qwen,
                "https://notz.ai" to null,
                "https://api.openai.com.evil.dev" to null,
                "not a url" to null,
                "" to null,
            )

        assertEquals(
            brands,
            brands.mapValues { (baseUrl) -> modelBrand("mistral", "mistral-large", baseUrl) },
        )
    }

    @Test
    fun theFallbackLetterComesFromTheNameAndElseFromTheLastSegmentOfTheId() {
        assertEquals("Meta Llama", brandFallback("org/llama-4", "Meta Llama"))
        assertEquals("llama-4", brandFallback("org/llama-4", "org/llama-4"))
        assertEquals("llama-4", brandFallback("llama-4", " "))
    }

    @Test
    fun aProviderTakesTheBrandOfItsIdentifierAndElseOfItsName() {
        val brands =
            mapOf(
                ("google" to "Google") to ModelBrand.Gemini,
                ("openai-proxy" to "Work") to ModelBrand.OpenAi,
                ("work" to "Kimi mirror") to ModelBrand.Kimi,
                ("my-proxy" to "Work") to null,
            )

        assertEquals(
            brands,
            brands.mapValues { (provider) -> providerBrand(provider.first, provider.second) },
        )
    }

    @Test
    fun everyMarkDrawsAndColorlessOnesFollowTheTextOfAnOverriddenTheme() {
        val schemes = mapOf(false to LightLemmaColorScheme, true to DarkLemmaColorScheme)
        compose.setContent {
            Column {
                for (dark in schemes.keys) {
                    LemmaTheme(darkTheme = dark) {
                        for (brand in ModelBrand.entries) {
                            ModelBrandIcon(brand, "", 24.dp, Modifier.testTag("$brand $dark"))
                        }
                    }
                }
            }
        }

        for ((dark, scheme) in schemes) {
            for (brand in ModelBrand.entries) {
                val colors = colorsOf("$brand $dark")
                assertTrue(colors.size > 1, "$brand draws nothing, dark = $dark")
                assertEquals(brand.followsText, scheme.text in colors, "$brand, dark = $dark")
            }
            assertTrue(Color(0xFF1783FF) in colorsOf("${ModelBrand.Kimi} $dark"))
        }
    }

    private fun colorsOf(tag: String): Set<Color> {
        val pixels = compose.onNodeWithTag(tag).captureToImage().toPixelMap()
        return buildSet {
            for (x in 0 until pixels.width) for (y in 0 until pixels.height) add(pixels[x, y])
        }
    }
}
