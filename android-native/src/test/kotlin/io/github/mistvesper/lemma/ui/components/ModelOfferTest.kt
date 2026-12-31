package io.github.mistvesper.lemma.ui.components

import io.github.mistvesper.lemma.client.sampleEndpointId
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.withEndpoints
import io.github.mistvesper.lemma.client.withFormats
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.Provider
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class ModelOfferTest {

    private val openai = sampleProvider("openai", "gpt-4o")
    private val choice = ModelChoice(sampleEndpointId("openai"), "gpt-4o")

    private fun Provider.named(name: String) = withEndpoints {
        copy(models = models.map { it.copy(name = name) })
    }

    @Test
    fun aModelIsToldApartOnceAnotherOneSharesItsNameOrItsId() {
        val format = ApiFormat.OPEN_AI_CHAT_COMPLETIONS
        val relay = sampleProvider("relay", "gpt-4o")
        val alias = sampleProvider("alias", "vendor/omni")

        assertNull(listOf(openai).distinguishingFormat(choice))
        assertNull(listOf(openai, alias).distinguishingFormat(choice))
        assertEquals(format, listOf(openai, relay).distinguishingFormat(choice))
        assertEquals(format, listOf(openai, relay.named("Relay 4o")).distinguishingFormat(choice))
        assertEquals(
            format,
            listOf(openai.named("Omni"), alias.named("Omni")).distinguishingFormat(choice),
        )
        assertEquals(
            format,
            listOf(openai.withFormats(ApiFormat.OPEN_AI_RESPONSES, format))
                .distinguishingFormat(choice),
        )
    }

    @Test
    fun modelsTheUserCannotPickShareNothing() {
        val off = sampleProvider("off", "gpt-4o", enabled = false)
        val idle =
            sampleProvider("idle", "gpt-4o").withEndpoints {
                copy(models = models.map { it.copy(enabled = false) })
            }

        assertNull(listOf(openai, off, idle).distinguishingFormat(choice))
        assertNull(listOf(openai).distinguishingFormat(ModelChoice("gone", "gpt-4o")))
    }
}
