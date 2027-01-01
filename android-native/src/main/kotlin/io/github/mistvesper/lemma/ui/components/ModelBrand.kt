package io.github.mistvesper.lemma.ui.components

import androidx.annotation.DrawableRes
import io.github.mistvesper.lemma.R
import java.net.URI
import java.net.URISyntaxException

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
        Regex("glm|zhipu|z-ai") to ModelBrand.Zhipu,
        Regex("kimi|moonshot") to ModelBrand.Kimi,
        Regex("qwen") to ModelBrand.Qwen,
        Regex("gpt|(?:^|/)o\\d|openai") to ModelBrand.OpenAi,
    )

private val HOST_BRANDS =
    listOf(
        Regex("""^api\.openai\.com$""") to ModelBrand.OpenAi,
        Regex("""^api\.anthropic\.com$""") to ModelBrand.Claude,
        Regex("""^generativelanguage\.googleapis\.com$""") to ModelBrand.Gemini,
        Regex("""^api\.deepseek\.com$""") to ModelBrand.DeepSeek,
        Regex("""(?:^|\.)(?:bigmodel\.cn|z\.ai)$""") to ModelBrand.Zhipu,
        Regex("""(?:^|\.)(?:moonshot\.cn|moonshot\.ai)$""") to ModelBrand.Kimi,
        Regex("""^dashscope(?:-[a-z]+)?\.aliyuncs\.com$""") to ModelBrand.Qwen,
    )

/** The brand of a catalog or declared [vendor]. */
internal fun vendorBrand(vendor: String): ModelBrand? = VENDOR_BRANDS[vendor]

/**
 * The brand of the model [id]: its declared [vendor], else a vendor its ID names, else the vendor
 * that serves the official API at [baseUrl].
 */
internal fun modelBrand(vendor: String, id: String, baseUrl: String): ModelBrand? =
    vendorBrand(vendor)
        ?: NAME_BRANDS.firstMatch(id.lowercase())
        ?: HOST_BRANDS.firstMatch(hostOf(baseUrl))

/**
 * The text whose first letter stands for a model without a brand: its display [name], or the last
 * path segment of its [id] while the name repeats the ID.
 */
internal fun brandFallback(id: String, name: String): String {
    val label = name.trim()
    return if (label.isEmpty() || label == id) id.substringAfterLast('/') else label
}

/** The brand of a provider: the vendor its [identifier] is, else one it or its [name] names. */
internal fun providerBrand(identifier: String, name: String): ModelBrand? =
    vendorBrand(identifier)
        ?: NAME_BRANDS.firstMatch(identifier.lowercase())
        ?: NAME_BRANDS.firstMatch(name.lowercase())

private fun List<Pair<Regex, ModelBrand>>.firstMatch(text: String): ModelBrand? =
    firstOrNull { (pattern) ->
        pattern.containsMatchIn(text)
    }
    ?.second

private fun hostOf(baseUrl: String): String =
    try {
        URI(baseUrl).host.orEmpty().lowercase()
    } catch (_: URISyntaxException) {
        ""
    }
