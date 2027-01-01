package io.github.mistvesper.lemma.ui.provider

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CapabilityCatalogItem
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.i18n.modelFeatureDescription
import io.github.mistvesper.lemma.i18n.modelFeatureLabel
import io.github.mistvesper.lemma.ui.components.ModelBrand
import io.github.mistvesper.lemma.ui.components.vendorBrand
import io.github.mistvesper.lemma.uniffi.capabilityEnabled
import io.github.mistvesper.lemma.uniffi.withCapability
import io.github.mistvesper.lemma.uniffi.withModelParam

/** What the editor shows of any capability or parameter. */
internal data class FeatureMeta(
    val key: String,
    val wire: String,
    val vendors: List<String>,
)

internal data class CapabilityEntry(val meta: FeatureMeta, val enabled: Boolean)

/** One row of the parameter list. */
internal sealed interface ParameterEntry {
    val meta: FeatureMeta
    val mounted: Boolean

    /** A request flag, which is on or off. */
    data class Flag(override val meta: FeatureMeta, override val mounted: Boolean) : ParameterEntry

    /** A request parameter, mounted while it has a [spec]. */
    data class Param(
        override val meta: FeatureMeta,
        val catalog: ParamCatalogItem,
        val spec: ParamSpec?,
    ) : ParameterEntry {
        override val mounted: Boolean
            get() = spec != null
    }
}

/** Where the library lists a parameter for a model of one vendor, in display order. */
internal enum class ParameterScope {
    ModelVendor,
    Standard,
    Generic,
    OtherVendors,
    Legacy,
}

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

private const val GENERIC_SCOPE = "generic"
private const val LEGACY_SCOPE = "legacy"

/** The vendors and scopes a catalog entry can name, in display order. */
internal val SCOPE_LABELS: List<ModelVendorOption> =
    KNOWN_MODEL_VENDORS +
        listOf(
            ModelVendorOption(GENERIC_SCOPE, R.string.provider_vendor_generic),
            ModelVendorOption(LEGACY_SCOPE, R.string.provider_vendor_legacy),
        )

/** Capabilities of the model itself; every other one only shapes requests. */
private val MODEL_CAPABILITIES =
    setOf("tools", "image_input", "audio_input", "file_input", "video_input")

/** The string naming the vendor of [brand]. */
@StringRes
internal fun brandLabel(brand: ModelBrand): Int? =
    KNOWN_MODEL_VENDORS.find { vendorBrand(it.value) == brand }?.labelRes

@Composable
@ReadOnlyComposable
internal fun featureLabelText(key: String): String =
    modelFeatureLabel(key)?.let { stringResource(it) } ?: key

@Composable
@ReadOnlyComposable
internal fun featureDescriptionText(key: String): String =
    modelFeatureDescription(key)?.let { stringResource(it) }.orEmpty()

/** Tool calling and input switches of [model] under [apiFormat]. */
internal fun capabilityEntries(
    model: Model,
    apiFormat: ApiFormat,
    capabilityCatalog: List<CapabilityCatalogItem>,
): List<CapabilityEntry> =
    capabilityCatalog
        .filter { it.apiFormat == apiFormat && it.key in MODEL_CAPABILITIES }
        .map { item ->
            CapabilityEntry(
                meta = FeatureMeta(item.key, item.wire, item.vendors),
                enabled = capabilityEnabled(model.capabilities, item.key),
            )
        }

/** Request parameters of [apiFormat], then the capabilities [capabilityEntries] leaves out. */
internal fun parameterEntries(
    model: Model,
    apiFormat: ApiFormat,
    capabilityCatalog: List<CapabilityCatalogItem>,
    paramCatalog: List<ParamCatalogItem>,
): List<ParameterEntry> {
    val byKey = model.params.associateBy { it.key }
    val params =
        paramCatalog
            .filter { it.apiFormat == apiFormat }
            .map { item ->
                val key = item.template.key
                ParameterEntry.Param(
                    meta = FeatureMeta(key, item.wire, item.vendors),
                    catalog = item,
                    spec = byKey[key],
                )
            }
    val flags =
        capabilityCatalog
            .filter { it.apiFormat == apiFormat && it.key !in MODEL_CAPABILITIES }
            .map { item ->
                ParameterEntry.Flag(
                    meta = FeatureMeta(item.key, item.wire, item.vendors),
                    mounted = capabilityEnabled(model.capabilities, item.key),
                )
            }
    return params + flags
}

/** The scope of a catalog entry limited to [vendors] for a model of [brand]. */
internal fun parameterScope(vendors: List<String>, brand: ModelBrand?): ParameterScope =
    when {
        vendors.isEmpty() -> ParameterScope.Standard
        GENERIC_SCOPE in vendors -> ParameterScope.Generic
        LEGACY_SCOPE in vendors -> ParameterScope.Legacy
        brand != null && vendors.any { vendorBrand(it) == brand } -> ParameterScope.ModelVendor
        else -> ParameterScope.OtherVendors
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

/** Returns [model] with the parameter or flag of [entry] added from its template, or removed. */
internal fun modelWithMounted(
    model: Model,
    apiFormat: ApiFormat,
    entry: ParameterEntry,
    mounted: Boolean,
): Model =
    when (entry) {
        is ParameterEntry.Flag -> modelWithCapability(model, apiFormat, entry.meta.key, mounted)
        is ParameterEntry.Param ->
            modelWithParam(
                model,
                apiFormat,
                entry.meta.key,
                entry.catalog.template.takeIf { mounted },
            )
    }
