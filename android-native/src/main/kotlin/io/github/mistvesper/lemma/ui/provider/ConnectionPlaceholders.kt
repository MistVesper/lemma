package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.core.ApiFormat

/**
 * The example base URL and the default request path a provider of one API format shows as hints.
 */
internal data class ConnectionPlaceholders(val baseUrl: String, val apiPath: String)

internal fun connectionPlaceholders(apiFormat: ApiFormat): ConnectionPlaceholders =
    when (apiFormat) {
        ApiFormat.OPEN_AI_RESPONSES ->
            ConnectionPlaceholders("https://api.example.com/v1", "/responses")
        ApiFormat.ANTHROPIC_MESSAGES ->
            ConnectionPlaceholders("https://api.example.com", "/v1/messages")
        ApiFormat.GOOGLE_GENERATIVE_AI ->
            ConnectionPlaceholders("https://api.example.com", "/v1beta/models/{model}:…")
        ApiFormat.OPEN_AI_CHAT_COMPLETIONS ->
            ConnectionPlaceholders("https://api.example.com/v1", "/chat/completions")
    }
