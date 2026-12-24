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
                    ApiFormat.OPEN_AI_CHAT_COMPLETIONS,
                    ApiFormat.OPEN_AI_RESPONSES,
                    ApiFormat.ANTHROPIC_MESSAGES,
                    ApiFormat.GOOGLE_GENERATIVE_AI,
                )
                .map { connectionPlaceholders(it) },
        )
    }
}
