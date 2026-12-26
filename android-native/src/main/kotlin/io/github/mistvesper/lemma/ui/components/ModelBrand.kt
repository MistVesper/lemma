package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import io.github.mistvesper.lemma.R

/**
 * A model vendor with a brand [mark], and an [accent] drawn over it when set; a mark that
 * [followsText] has no color of its own and takes that of the text.
 */
internal enum class ModelBrand(
    @DrawableRes val mark: Int,
    val followsText: Boolean = false,
    @DrawableRes val accent: Int? = null,
) {
    OpenAi(R.drawable.brand_openai, followsText = true),
    Claude(R.drawable.brand_claude),
    Gemini(R.drawable.brand_gemini),
    DeepSeek(R.drawable.brand_deepseek),
    Zhipu(R.drawable.brand_zhipu),
    Kimi(R.drawable.brand_kimi, followsText = true, accent = R.drawable.brand_kimi_accent),
    Qwen(R.drawable.brand_qwen),
}

private val VENDOR_BRANDS =
    mapOf(
        "openai" to ModelBrand.OpenAi,
        "anthropic" to ModelBrand.Claude,
        "gemini" to ModelBrand.Gemini,
        "google" to ModelBrand.Gemini,
        "deepseek" to ModelBrand.DeepSeek,
        "glm" to ModelBrand.Zhipu,
        "kimi" to ModelBrand.Kimi,
        "qwen" to ModelBrand.Qwen,
    )

private val NAME_BRANDS =
    listOf(
        Regex("claude") to ModelBrand.Claude,
        Regex("gemini") to ModelBrand.Gemini,
        Regex("deepseek") to ModelBrand.DeepSeek,
        Regex("glm|zhipu") to ModelBrand.Zhipu,
        Regex("kimi|moonshot") to ModelBrand.Kimi,
        Regex("qwen") to ModelBrand.Qwen,
        Regex("gpt|^o\\d|openai") to ModelBrand.OpenAi,
    )

/** The brand of the model [id]: its declared [vendor], else a vendor its ID names. */
internal fun modelBrand(vendor: String, id: String): ModelBrand? =
    VENDOR_BRANDS[vendor] ?: brandNamedIn(id)

/** The brand of a provider: the vendor its [identifier] is, else one it or its [name] names. */
internal fun providerBrand(identifier: String, name: String): ModelBrand? =
    VENDOR_BRANDS[identifier] ?: brandNamedIn(identifier) ?: brandNamedIn(name)

private fun brandNamedIn(text: String): ModelBrand? {
    val lowercase = text.lowercase()
    return NAME_BRANDS.firstOrNull { (pattern) -> pattern.containsMatchIn(lowercase) }?.second
}
