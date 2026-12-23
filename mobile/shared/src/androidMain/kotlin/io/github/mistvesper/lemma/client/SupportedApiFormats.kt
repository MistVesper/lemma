package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.core.ApiFormat

/** Supported provider API formats shown in creation pickers. */
val SUPPORTED_API_FORMATS: List<ApiFormat> =
    listOf(
        ApiFormat.OPEN_AI_COMPATIBLE,
        ApiFormat.OPEN_AI_RESPONSES,
        ApiFormat.ANTHROPIC,
        ApiFormat.GEMINI,
    )
