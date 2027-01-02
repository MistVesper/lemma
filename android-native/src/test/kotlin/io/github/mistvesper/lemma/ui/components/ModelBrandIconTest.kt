package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.NativeGraphicsRule
import io.github.mistvesper.lemma.surface.ResolvedVendor
import io.github.mistvesper.lemma.theme.DarkLemmaColorScheme
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.LightLemmaColorScheme
import io.github.mistvesper.lemma.uniffi.resolveModelVendor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

/** The Kimi dot and the marks of Claude, DeepSeek, and Qwen. */
private val BRAND_COLORS =
    setOf(0xFF1783FF.toInt(), 0xFFD97757.toInt(), 0xFF4D6BFE.toInt(), 0xFF082DFF.toInt())

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ModelBrandIconTest {

    @get:Rule(order = 0) val nativeGraphics = NativeGraphicsRule()
    @get:Rule(order = 1) val compose = createComposeRule()

    @Test
    fun aModelTakesTheBrandOfItsResolvedVendor() {
        val brands =
            mapOf(
                ("google" to "claude-opus-5") to ModelBrand.Gemini,
                ("" to "claude-opus-5") to ModelBrand.Claude,
                ("" to "deepseek-chat") to ModelBrand.DeepSeek,
                ("" to "z-ai/glm-5") to ModelBrand.Glm,
                ("" to "moonshot-v1-8k") to ModelBrand.Kimi,
                ("" to "qwen3-max") to ModelBrand.Qwen,
                ("" to "gpt-5.4") to ModelBrand.OpenAi,
                ("" to "mistral-large") to null,
                ("acme" to "gpt-5.4") to null,
            )
        val resolved = mutableMapOf<Pair<String, String>, ModelBrand?>()
        compose.setContent {
            for (model in brands.keys) {
                val brand = rememberModelBrand(model.first, model.second, "https://proxy.dev")
                SideEffect { resolved[model] = brand }
            }
        }

        compose.runOnIdle { assertEquals(brands, resolved) }
    }

    @Test
    fun aDeclaredVendorWithoutABrandStaysCustomOnAnOfficialHost() {
        assertEquals(
            ResolvedVendor.Custom("acme"),
            resolveModelVendor("acme", "gpt-5", "https://api.openai.com/v1"),
        )
    }

    @Test
    fun theFallbackLetterComesFromTheNameAndElseFromTheLastSegmentOfTheId() {
        assertEquals("Meta Llama", brandFallback("org/llama-4", "Meta Llama"))
        assertEquals("llama-4", brandFallback("org/llama-4", "org/llama-4"))
        assertEquals("llama-4", brandFallback("llama-4", " "))
    }

    @Test
    fun monochromeMarksDrawInTheTintWithoutBrandColors() {
        val tint = Color(0xFF336699)
        compose.setContent {
            LemmaTheme {
                Column {
                    for (brand in ModelBrand.entries) {
                        ModelBrandIcon(
                            brand = brand,
                            fallback = "",
                            size = 24.dp,
                            modifier = Modifier.testTag("$brand"),
                            monochrome = true,
                            tint = tint,
                        )
                    }
                }
            }
        }

        for (brand in ModelBrand.entries) {
            val opaque = colorsOf("$brand").filter { it.alpha == 1f }
            assertTrue(tint in opaque, "$brand is not tinted")
            assertTrue(
                opaque.none { it.toArgb() in BRAND_COLORS },
                "$brand keeps a brand color",
            )
        }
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
