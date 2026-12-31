package io.github.mistvesper.lemma.ui.provider

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CapabilityCatalogItem
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.core.ParamSurface
import io.github.mistvesper.lemma.i18n.modelFeatureLabel
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.uniffi.capabilityEnabled
import io.github.mistvesper.lemma.uniffi.withCapability
import io.github.mistvesper.lemma.uniffi.withModelParam

internal data class FeatureSummaryMeta(
    val key: String,
    val wire: String,
    val vendors: List<String>,
)

internal data class BasicCapabilityEntry(val meta: FeatureSummaryMeta, val enabled: Boolean)

internal sealed interface ExtendedFeatureEntry {
    val meta: FeatureSummaryMeta

    data class WebCapability(override val meta: FeatureSummaryMeta, val mounted: Boolean) :
        ExtendedFeatureEntry

    data class Param(
        override val meta: FeatureSummaryMeta,
        val catalog: ParamCatalogItem,
        val spec: ParamSpec?,
    ) : ExtendedFeatureEntry
}

internal enum class VendorTagTone {
    OpenAi,
    DeepSeek,
    Glm,
    Kimi,
    Qwen,
    Warning,
}

internal data class VendorBadgeSpec(@StringRes val labelRes: Int, val tone: VendorTagTone)

internal data class ModelVendorOption(val value: String, @StringRes val labelRes: Int)

internal val KNOWN_MODEL_VENDORS: List<ModelVendorOption> =
    listOf(
        ModelVendorOption("openai", R.string.provider_vendor_openai),
        ModelVendorOption("anthropic", R.string.provider_vendor_anthropic),
        ModelVendorOption("gemini", R.string.provider_vendor_gemini),
        ModelVendorOption("deepseek", R.string.provider_vendor_deepseek),
        ModelVendorOption("glm", R.string.provider_vendor_glm),
        ModelVendorOption("kimi", R.string.provider_vendor_kimi),
        ModelVendorOption("qwen", R.string.provider_vendor_qwen),
    )

private val VENDOR_BADGE_SPECS: Map<String, VendorBadgeSpec> =
    mapOf(
        "openai" to VendorBadgeSpec(R.string.provider_vendor_openai, VendorTagTone.OpenAi),
        "deepseek" to VendorBadgeSpec(R.string.provider_vendor_deepseek, VendorTagTone.DeepSeek),
        "glm" to VendorBadgeSpec(R.string.provider_vendor_glm, VendorTagTone.Glm),
        "kimi" to VendorBadgeSpec(R.string.provider_vendor_kimi, VendorTagTone.Kimi),
        "qwen" to VendorBadgeSpec(R.string.provider_vendor_qwen, VendorTagTone.Qwen),
        "generic" to VendorBadgeSpec(R.string.provider_vendor_generic, VendorTagTone.Warning),
        "legacy" to VendorBadgeSpec(R.string.provider_vendor_legacy, VendorTagTone.Warning),
    )

/** Looks up the badge metadata for [vendor], or null for unlisted vendor tokens. */
internal fun vendorBadgeSpec(vendor: String): VendorBadgeSpec? = VENDOR_BADGE_SPECS[vendor]

@Composable
@ReadOnlyComposable
internal fun VendorTagTone.color(): Color =
    when (this) {
        VendorTagTone.OpenAi -> LemmaTheme.colors.vendorOpenai
        VendorTagTone.DeepSeek -> LemmaTheme.colors.vendorDeepseek
        VendorTagTone.Glm -> LemmaTheme.colors.vendorGlm
        VendorTagTone.Kimi -> LemmaTheme.colors.vendorKimi
        VendorTagTone.Qwen -> LemmaTheme.colors.vendorQwen
        VendorTagTone.Warning -> LemmaTheme.colors.warning
    }

@Composable
@ReadOnlyComposable
internal fun featureLabelText(key: String): String =
    modelFeatureLabel(key)?.let { stringResource(it) } ?: key

/** Basic capability switch rows for [model] under [apiFormat]. */
internal fun basicCapabilityEntries(
    model: Model,
    apiFormat: ApiFormat,
    capabilityCatalog: List<CapabilityCatalogItem>,
): List<BasicCapabilityEntry> = capabilityCatalog.mapNotNull { item ->
    if (item.apiFormat != apiFormat || item.surface != ParamSurface.CAPABILITY) {
        null
    } else {
        BasicCapabilityEntry(
            meta = FeatureSummaryMeta(item.key, item.wire, item.vendors),
            enabled = capabilityEnabled(model.capabilities, item.key),
        )
    }
}

/** Optional web capability flags and request parameters for [model] under [apiFormat]. */
internal fun extendedFeatureEntries(
    model: Model,
    apiFormat: ApiFormat,
    capabilityCatalog: List<CapabilityCatalogItem>,
    paramCatalog: List<ParamCatalogItem>,
): List<ExtendedFeatureEntry> {
    val webCaps = capabilityCatalog.mapNotNull { item ->
        if (item.apiFormat != apiFormat || item.surface != ParamSurface.WEB) {
            null
        } else {
            ExtendedFeatureEntry.WebCapability(
                meta = FeatureSummaryMeta(item.key, item.wire, item.vendors),
                mounted = capabilityEnabled(model.capabilities, item.key),
            )
        }
    }
    val byKey = model.params.associateBy { it.key }
    val params = paramCatalog.mapNotNull { item ->
        if (item.apiFormat != apiFormat) {
            null
        } else {
            val key = item.template.key
            ExtendedFeatureEntry.Param(
                meta = FeatureSummaryMeta(key, item.wire, item.vendors),
                catalog = item,
                spec = byKey[key],
            )
        }
    }
    return webCaps + params
}

/** Returns [model] with capability [key] set to [enabled], in catalog order for [apiFormat]. */
internal fun modelWithCapability(
    model: Model,
    apiFormat: ApiFormat,
    key: String,
    enabled: Boolean,
): Model = model.copy(capabilities = withCapability(apiFormat, model.capabilities, key, enabled))

/** Returns [model] with parameter [key] updated to [nextSpec] (or removed when null). */
internal fun modelWithParam(
    model: Model,
    apiFormat: ApiFormat,
    key: String,
    nextSpec: ParamSpec?,
): Model = model.copy(params = withModelParam(apiFormat, model.params, key, nextSpec))
