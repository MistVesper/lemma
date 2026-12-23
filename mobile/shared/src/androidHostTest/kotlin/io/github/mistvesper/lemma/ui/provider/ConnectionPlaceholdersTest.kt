package io.github.mistvesper.lemma.ui.provider

import io.github.mistvesper.lemma.core.ApiFormat
import kotlin.test.Test
import kotlin.test.assertEquals

class ConnectionPlaceholdersTest {

    @Test
    fun eachApiFormatHintsItsOwnBaseUrlAndRequestPath() {
        assertEquals(
            listOf(
                ConnectionPlaceholders("https://api.example.com/v1", "/chat/completions"),
                ConnectionPlaceholders("https://api.example.com/v1", "/responses"),
                ConnectionPlaceholders("https://api.example.com", "/v1/messages"),
                ConnectionPlaceholders("https://api.example.com", "/v1beta/models/{model}:…"),
            ),
            listOf(
                    ApiFormat.OPEN_AI_COMPATIBLE,
                    ApiFormat.OPEN_AI_RESPONSES,
                    ApiFormat.ANTHROPIC,
                    ApiFormat.GEMINI,
                )
                .map { connectionPlaceholders(it) },
        )
    }
}
