package io.github.mistvesper.lemma.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat

/** The localized name of this API format. */
@Composable
@ReadOnlyComposable
internal fun ApiFormat.label(): String =
    stringResource(
        when (this) {
            ApiFormat.OPEN_AI_RESPONSES -> R.string.provider_api_format_openai_responses
            ApiFormat.ANTHROPIC_MESSAGES -> R.string.provider_api_format_anthropic_messages
            ApiFormat.GOOGLE_GENERATIVE_AI -> R.string.provider_api_format_google_generative_ai
            ApiFormat.OPEN_AI_CHAT_COMPLETIONS ->
                R.string.provider_api_format_openai_chat_completions
        }
    )

/** The localized name of this API format without its vendor prefix, for lists and badges. */
@Composable
@ReadOnlyComposable
internal fun ApiFormat.shortLabel(): String =
    stringResource(
        when (this) {
            ApiFormat.OPEN_AI_RESPONSES -> R.string.provider_api_format_short_openai_responses
            ApiFormat.ANTHROPIC_MESSAGES -> R.string.provider_api_format_short_anthropic_messages
            ApiFormat.GOOGLE_GENERATIVE_AI ->
                R.string.provider_api_format_short_google_generative_ai
            ApiFormat.OPEN_AI_CHAT_COMPLETIONS ->
                R.string.provider_api_format_short_openai_chat_completions
        }
    )
