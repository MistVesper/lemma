package io.github.mistvesper.lemma.client

import com.google.protobuf.Timestamp
import io.github.mistvesper.gen.lemma.v1.ApiFormat
import io.github.mistvesper.gen.lemma.v1.Model
import io.github.mistvesper.gen.lemma.v1.ParamSpec
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.ProviderSource
import io.github.mistvesper.gen.lemma.v1.boolDomain
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.gen.lemma.v1.intRangeDomain
import io.github.mistvesper.gen.lemma.v1.model
import io.github.mistvesper.gen.lemma.v1.modelCapabilities
import io.github.mistvesper.gen.lemma.v1.paramSpec
import kotlin.time.Duration.Companion.nanoseconds
import kotlin.time.Duration.Companion.seconds

private const val ANTHROPIC_DEFAULT_MAX_TOKENS = 32_768L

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

/** Whether this provider originates from built-in presets rather than user creation. */
val Provider.isPredefined: Boolean
    get() = source == ProviderSource.PROVIDER_SOURCE_PREDEFINED

/** Returns a copy of this [Model] with only `capabilities.tools` toggled, preserving all params. */
fun Model.withTools(enabled: Boolean): Model = copy {
    capabilities = capabilities.copy { tools = enabled }
}

/**
 * Builds a new custom [Model] entry with [id], tool-calling capability [tools], and the streaming
 * parameter defaults expected by the engine for [apiFormat].
 */
fun newCustomModel(
    id: String,
    tools: Boolean,
    apiFormat: ApiFormat = ApiFormat.API_FORMAT_OPENAI,
): Model = model {
    this.id = id
    name = id
    enabled = true
    capabilities = modelCapabilities {
        this.tools = tools
        streamIncludeUsage = apiFormat == ApiFormat.API_FORMAT_OPENAI
    }
    params.addAll(defaultModelParams(apiFormat))
}

private fun defaultModelParams(apiFormat: ApiFormat): List<ParamSpec> {
    val streamOn = paramSpec {
        key = "stream"
        flag = boolDomain { defaultValue = true }
    }
    val storeOff = paramSpec {
        key = "store"
        flag = boolDomain { defaultValue = false }
    }
    return when (apiFormat) {
        ApiFormat.API_FORMAT_OPENAI_RESPONSES,
        ApiFormat.API_FORMAT_GEMINI -> listOf(streamOn, storeOff)
        ApiFormat.API_FORMAT_ANTHROPIC ->
            listOf(
                streamOn,
                paramSpec {
                    key = "max_tokens"
                    intRange = intRangeDomain {
                        min = 1L
                        max = ANTHROPIC_DEFAULT_MAX_TOKENS
                        defaultValue = ANTHROPIC_DEFAULT_MAX_TOKENS
                    }
                },
            )
        else -> listOf(streamOn)
    }
}
