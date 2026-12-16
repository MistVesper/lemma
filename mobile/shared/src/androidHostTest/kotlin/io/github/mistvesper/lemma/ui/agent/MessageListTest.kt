package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.gen.lemma.v1.copy
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.sampleProvider
import kotlin.test.Test
import kotlin.test.assertEquals

class MessageListTest {

    private val reply =
        sampleMessage("a1", MessageRole.MESSAGE_ROLE_ASSISTANT, providerId = "openai")

    @Test
    fun aReplyNamesItsProviderWhenTheProviderIsKnownAndNamed() {
        val named = sampleProvider("openai")
        val modeled = reply.copy { model = "gpt-4o" }

        assertEquals(
            listOf(null, "gpt-4o", "gpt-4o", "openai · gpt-4o"),
            listOf(
                    reply to listOf(named),
                    modeled to emptyList(),
                    modeled to listOf(sampleProvider("openai", name = "")),
                    modeled to listOf(sampleProvider("other"), named),
                )
                .map { (message, providers) -> messageSource(message, providers) },
        )
    }
}
