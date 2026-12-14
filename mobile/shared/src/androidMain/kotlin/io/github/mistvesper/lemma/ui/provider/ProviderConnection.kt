package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.gen.lemma.v1.ApiFormat

private val BASE_URL_PATTERN = Regex("""^https?://\S+$""")

/** Whether [baseUrl] names an HTTP or HTTPS endpoint. */
internal fun isBaseUrlValid(baseUrl: String): Boolean = BASE_URL_PATTERN.matches(baseUrl.trim())

/** Whether [baseUrl] is filled in but is not an HTTP or HTTPS endpoint. */
internal fun isBaseUrlInvalid(baseUrl: String): Boolean =
    baseUrl.isNotBlank() && !isBaseUrlValid(baseUrl)

/**
 * The example base URL and the default request path a provider of one API format shows as hints.
 */
internal data class ConnectionPlaceholders(val baseUrl: String, val apiPath: String)

internal fun connectionPlaceholders(apiFormat: ApiFormat): ConnectionPlaceholders =
    when (apiFormat) {
        ApiFormat.API_FORMAT_OPENAI_RESPONSES ->
            ConnectionPlaceholders("https://api.example.com/v1", "/responses")
        ApiFormat.API_FORMAT_ANTHROPIC ->
            ConnectionPlaceholders("https://api.example.com", "/v1/messages")
        ApiFormat.API_FORMAT_GEMINI ->
            ConnectionPlaceholders("https://api.example.com", "/v1beta/models/{model}:…")
        ApiFormat.API_FORMAT_OPENAI,
        ApiFormat.API_FORMAT_UNSPECIFIED,
        ApiFormat.UNRECOGNIZED ->
            ConnectionPlaceholders("https://api.example.com/v1", "/chat/completions")
    }
