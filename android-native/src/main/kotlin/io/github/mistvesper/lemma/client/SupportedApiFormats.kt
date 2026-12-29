package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.core.ApiFormat

/**
 * Supported provider API formats shown in creation pickers, in the canonical order of the engine.
 */
val SUPPORTED_API_FORMATS: List<ApiFormat> =
    listOf(
        ApiFormat.OPEN_AI_RESPONSES,
        ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
        ApiFormat.ANTHROPIC_MESSAGES,
        ApiFormat.GOOGLE_GENERATIVE_AI,
    )
