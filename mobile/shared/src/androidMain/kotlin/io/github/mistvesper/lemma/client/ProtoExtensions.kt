package io.github.mistvesper.lemma.client

import com.google.protobuf.Timestamp
import io.github.mistvesper.gen.lemma.v1.ApiFormat
import io.github.mistvesper.gen.lemma.v1.Model
import io.github.mistvesper.gen.lemma.v1.ModelTemplate
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.ProviderSource
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.model
import kotlin.time.Duration.Companion.nanoseconds
import kotlin.time.Duration.Companion.seconds

private const val MILLIS_PER_SECOND = 1_000L
private const val NANOS_PER_MILLI = 1_000_000L

/** Supported provider API formats shown in creation pickers. */
val SUPPORTED_API_FORMATS: List<ApiFormat> =
    listOf(
        ApiFormat.API_FORMAT_OPENAI,
        ApiFormat.API_FORMAT_OPENAI_RESPONSES,
        ApiFormat.API_FORMAT_ANTHROPIC,
        ApiFormat.API_FORMAT_GEMINI,
    )

/** Converts a Protobuf [Timestamp] to Unix epoch milliseconds. */
fun Timestamp.epochMillis(): Long = (seconds.seconds + nanos.nanoseconds).inWholeMilliseconds

/** Converts Unix epoch milliseconds to a Protobuf [Timestamp]. */
fun epochTimestamp(millis: Long): Timestamp =
    Timestamp.newBuilder()
        .setSeconds(Math.floorDiv(millis, MILLIS_PER_SECOND))
        .setNanos((Math.floorMod(millis, MILLIS_PER_SECOND) * NANOS_PER_MILLI).toInt())
        .build()

/** Whether this provider originates from built-in presets rather than user creation. */
val Provider.isPredefined: Boolean
    get() = source == ProviderSource.PROVIDER_SOURCE_PREDEFINED

/** Returns a copy of this [Model] with only `capabilities.tools` toggled, preserving all params. */
fun Model.withTools(enabled: Boolean): Model = copy {
    capabilities = capabilities.copy { tools = enabled }
}

/**
 * Builds an enabled [Model] with [id] and the capabilities and parameters of [template], the
 * defaults the engine gives a model missing from a provider list of the template's format; a model
 * without either when [template] is null.
 */
fun newModel(id: String, template: ModelTemplate?): Model = model {
    this.id = id
    name = id
    enabled = true
    if (template != null) {
        capabilities = template.capabilities
        params.addAll(template.paramsList)
    }
}
