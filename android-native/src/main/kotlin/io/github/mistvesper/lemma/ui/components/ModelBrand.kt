package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.KnownVendor
import io.github.mistvesper.lemma.surface.ResolvedVendor
import io.github.mistvesper.lemma.uniffi.resolveModelVendor

/**
 * A model vendor with a brand [mark], an [accent] drawn over it when set, and a single-color
 * [monoMark] for tags; a mark that [followsText] has no color of its own and takes that of the
 * text.
 */
internal enum class ModelBrand(
    @DrawableRes val mark: Int,
    @DrawableRes val monoMark: Int,
    val followsText: Boolean = false,
    @DrawableRes val accent: Int? = null,
) {
    OpenAi(R.drawable.brand_openai, R.drawable.brand_openai, followsText = true),
    Claude(R.drawable.brand_claude, R.drawable.brand_claude_mono),
    Gemini(R.drawable.brand_gemini, R.drawable.brand_gemini_mono),
    DeepSeek(R.drawable.brand_deepseek, R.drawable.brand_deepseek_mono),
    Glm(R.drawable.brand_zai, R.drawable.brand_zai, followsText = true),
    Kimi(
        R.drawable.brand_kimi,
        R.drawable.brand_kimi,
        followsText = true,
        accent = R.drawable.brand_kimi_accent,
    ),
    Qwen(R.drawable.brand_qwen, R.drawable.brand_qwen_mono),
}

/** The brand of this vendor. */
internal val KnownVendor.brand: ModelBrand
    get() =
        when (this) {
            KnownVendor.OPENAI -> ModelBrand.OpenAi
            KnownVendor.ANTHROPIC -> ModelBrand.Claude
            KnownVendor.GEMINI -> ModelBrand.Gemini
            KnownVendor.DEEPSEEK -> ModelBrand.DeepSeek
            KnownVendor.GLM -> ModelBrand.Glm
            KnownVendor.KIMI -> ModelBrand.Kimi
            KnownVendor.QWEN -> ModelBrand.Qwen
        }

/** The known vendor this resolves to; null for a custom one. */
internal val ResolvedVendor.known: KnownVendor?
    get() =
        when (this) {
            is ResolvedVendor.Known -> v1
            is ResolvedVendor.Custom -> null
        }

/** The brand of the model [id] with the declared [vendor] at [baseUrl]. */
@Composable
internal fun rememberModelBrand(vendor: String, id: String, baseUrl: String): ModelBrand? =
    remember(vendor, id, baseUrl) { resolveModelVendor(vendor, id, baseUrl)?.known?.brand }

/**
 * The text whose first letter stands for a model without a brand: its display [name], or the last
 * path segment of its [id] while the name repeats the ID.
 */
internal fun brandFallback(id: String, name: String): String {
    val label = name.trim()
    return if (label.isEmpty() || label == id) id.substringAfterLast('/') else label
}
