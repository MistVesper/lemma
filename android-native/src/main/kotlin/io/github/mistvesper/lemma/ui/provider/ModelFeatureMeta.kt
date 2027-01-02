package io.github.mistvesper.lemma.ui.provider

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CapabilityCatalogItem
import io.github.mistvesper.lemma.core.ExtensionScope
import io.github.mistvesper.lemma.core.KnownVendor
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.i18n.modelFeatureDescription
import io.github.mistvesper.lemma.i18n.modelFeatureLabel
import io.github.mistvesper.lemma.surface.ResolvedVendor
import io.github.mistvesper.lemma.ui.components.known
import io.github.mistvesper.lemma.uniffi.capabilityEnabled
import io.github.mistvesper.lemma.uniffi.withCapability
import io.github.mistvesper.lemma.uniffi.withModelParam

/** What the editor shows of any capability or parameter. */
internal data class FeatureMeta(
    val key: String,
    val wire: String,
    val scope: ExtensionScope,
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

/** The scopes of the first library zone, whose parameters suit the model. */
private val SUITABLE_SCOPES =
    setOf(ParameterScope.ModelVendor, ParameterScope.Standard, ParameterScope.Generic)

/** The string naming this vendor. */
@get:StringRes
internal val KnownVendor.labelRes: Int
    get() =
        when (this) {
            KnownVendor.OPENAI -> R.string.provider_vendor_openai
            KnownVendor.ANTHROPIC -> R.string.provider_vendor_anthropic
            KnownVendor.GEMINI -> R.string.provider_vendor_gemini
            KnownVendor.DEEPSEEK -> R.string.provider_vendor_deepseek
            KnownVendor.GLM -> R.string.provider_vendor_glm
            KnownVendor.KIMI -> R.string.provider_vendor_kimi
            KnownVendor.QWEN -> R.string.provider_vendor_qwen
        }

/** The name a model declares this vendor by. */
internal val KnownVendor.slug: String
    get() = name.lowercase()

/** Capabilities of the model itself; every other one only shapes requests. */
private val MODEL_CAPABILITIES =
    setOf("tools", "image_input", "audio_input", "file_input", "video_input")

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
                meta = FeatureMeta(item.key, item.wire, item.scope),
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
                    meta = FeatureMeta(key, item.wire, item.scope),
                    catalog = item,
                    spec = byKey[key],
                )
            }
    val flags =
        capabilityCatalog
            .filter { it.apiFormat == apiFormat && it.key !in MODEL_CAPABILITIES }
            .map { item ->
                ParameterEntry.Flag(
                    meta = FeatureMeta(item.key, item.wire, item.scope),
                    mounted = capabilityEnabled(model.capabilities, item.key),
                )
            }
    return params + flags
}

/** Where the library lists a catalog entry of [scope] for a model of [vendor]. */
internal fun parameterScope(scope: ExtensionScope, vendor: ResolvedVendor?): ParameterScope =
    when (scope) {
        ExtensionScope.Standard -> ParameterScope.Standard
        ExtensionScope.Generic -> ParameterScope.Generic
        ExtensionScope.Legacy -> ParameterScope.Legacy
        is ExtensionScope.Vendors ->
            if (vendor?.known in scope.v1) ParameterScope.ModelVendor
            else ParameterScope.OtherVendors
    }

/**
 * [parameters] in library order for a model of [vendor], split into those that suit the model and
 * the rest, without an empty zone.
 */
internal fun libraryZones(
    parameters: List<ParameterEntry>,
    vendor: ResolvedVendor?,
): List<List<ParameterEntry>> =
    parameters
        .map { parameterScope(it.meta.scope, vendor) to it }
        .sortedBy { (scope) -> scope }
        .partition { (scope) -> scope in SUITABLE_SCOPES }
        .toList()
        .filter { it.isNotEmpty() }
        .map { zone -> zone.map { (_, entry) -> entry } }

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
