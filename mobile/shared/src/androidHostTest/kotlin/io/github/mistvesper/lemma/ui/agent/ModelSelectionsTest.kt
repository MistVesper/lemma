package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.gen.lemma.v1.MessageRole
import io.github.mistvesper.lemma.client.sampleMessage
import io.github.mistvesper.lemma.client.samplePredefinedProvider
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.data.ModelSelection
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class ModelSelectionsTest {

    private val openai = sampleProvider("openai", "gpt-4o", "gpt-4o-mini")
    private val disabled = sampleProvider("disabled", "m1", enabled = false)
    private val empty = sampleProvider("empty")

    private fun msg(
        id: String,
        role: MessageRole,
        providerId: String? = null,
        model: String? = null,
    ) = sampleMessage(id, role, providerId, model)

    @Test
    fun theDefaultKeepsTheStoredModelWhileItIsOffered() {
        val stored = ModelSelection("openai", "gpt-4o-mini")

        assertEquals(stored, defaultSelection(listOf(openai), stored))
    }

    @Test
    fun theDefaultFallsBackToTheFirstModelOfTheFirstEnabledProviderWithModels() {
        val stored = ModelSelection("disabled", "m1")

        assertEquals(
            ModelSelection("openai", "gpt-4o"),
            defaultSelection(listOf(disabled, empty, openai), stored),
        )
        assertNull(defaultSelection(listOf(disabled, empty), stored))
    }

    @Test
    fun enabledPredefinedProvidersOfferTheirBuiltInModels() {
        val deepseek =
            samplePredefinedProvider(
                "deepseek",
                "deepseek-flash",
                "deepseek-v4-pro",
                enabled = true,
                apiKey = "sk-deepseek",
            )

        assertEquals(
            ModelSelection("deepseek", "deepseek-flash"),
            defaultSelection(listOf(deepseek, openai), stored = null),
        )
        assertEquals(
            ModelSelection("deepseek", "deepseek-v4-pro"),
            defaultSelection(
                listOf(deepseek, openai),
                ModelSelection("deepseek", "deepseek-v4-pro"),
            ),
        )
    }

    @Test
    fun theLastUsedModelIsTheModelOfTheNewestReplyThatNamesOne() {
        val newestFirst =
            listOf(
                msg("4", MessageRole.MESSAGE_ROLE_USER),
                msg("3", MessageRole.MESSAGE_ROLE_ASSISTANT),
                msg(
                    "2",
                    MessageRole.MESSAGE_ROLE_ASSISTANT,
                    providerId = "openai",
                    model = "gpt-4o-mini",
                ),
                msg(
                    "1",
                    MessageRole.MESSAGE_ROLE_ASSISTANT,
                    providerId = "openai",
                    model = "gpt-4o",
                ),
            )

        assertEquals(
            ModelSelection("openai", "gpt-4o-mini"),
            lastUsedSelection(newestFirst, listOf(openai)),
        )
    }

    @Test
    fun noModelIsLastUsedUnlessTheNewestReplyNamesAnOfferedModel() {
        val older =
            msg("1", MessageRole.MESSAGE_ROLE_ASSISTANT, providerId = "openai", model = "gpt-4o")

        assertNull(
            lastUsedSelection(listOf(msg("2", MessageRole.MESSAGE_ROLE_USER)), listOf(openai))
        )
        assertNull(
            lastUsedSelection(
                listOf(
                    msg(
                        "2",
                        MessageRole.MESSAGE_ROLE_ASSISTANT,
                        providerId = "disabled",
                        model = "m1",
                    ),
                    older,
                ),
                listOf(openai, disabled),
            )
        )
        assertNull(
            lastUsedSelection(
                listOf(msg("2", MessageRole.MESSAGE_ROLE_ASSISTANT, model = "gpt-4o"), older),
                listOf(openai),
            )
        )
    }
}
