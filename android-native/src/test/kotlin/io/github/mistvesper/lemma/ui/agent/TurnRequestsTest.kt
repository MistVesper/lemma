package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.OPENAI_ENDPOINT
import io.github.mistvesper.lemma.client.sampleModel
import io.github.mistvesper.lemma.client.sampleProvider
import io.github.mistvesper.lemma.client.withEndpoints
import io.github.mistvesper.lemma.core.CapabilityKey
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.core.ParamState
import io.github.mistvesper.lemma.core.ParamValue
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.core.TurnParams
import io.github.mistvesper.lemma.core.WebSearchMode
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class TurnRequestsTest {

    @Test
    fun resolvesPillAndPaneControlsAndPinsTurnTarget() {
        val model =
            sampleModel("gpt-5").let { base ->
                base.copy(
                    capabilities = base.capabilities + CapabilityKey.DEEPSEEK_WEB_SEARCH,
                    params =
                        listOf(
                            ParamSpec(
                                "reasoning_effort",
                                ParamDomain.Enum(listOf("low", "high"), "high"),
                            ),
                            ParamSpec("temperature", ParamDomain.FloatRange(0.0, 2.0, null)),
                            ParamSpec("stream", ParamDomain.Bool(true)),
                        ),
                )
            }
        val providers =
            listOf(sampleProvider("openai").withEndpoints { copy(models = listOf(model)) })
        val choice = ModelChoice(OPENAI_ENDPOINT, "gpt-5")
        val modelKey = requestModelKey(choice)
        val initial =
            SessionSettings(
                model = null,
                webSearchMode = WebSearchMode.BUILTIN,
                params = mapOf(modelKey to mapOf("temperature" to ParamState.Float(true, 0.3))),
            )

        val resolved = providers.turnControlsOf(choice, initial)
        assertTrue(resolved.builtinWebSearch)
        assertEquals(WebSearchMode.BUILTIN, resolved.webSearchMode)
        val pills = pillParams(resolved.controls)
        assertEquals(listOf("reasoning_effort"), pills.map { it.name })
        assertEquals("high", pillLevel(pills))
        val pane = paneParams(resolved.controls, resolved.webSearchMode)
        assertEquals(listOf("temperature", "stream"), pane.map { it.name })

        val prepared = assertNotNull(providers.prepareTurn(choice, initial))
        assertEquals(WebSearchMode.BUILTIN, prepared.target.webSearchMode)
        assertEquals(
            TurnParams.Explicit(
                mapOf(
                    "reasoning_effort" to ParamValue.Str("high"),
                    "temperature" to ParamValue.Float(0.3),
                    "stream" to ParamValue.Bool(true),
                )
            ),
            prepared.target.params,
        )
        assertEquals(choice, prepared.pinnedSettings.model)
        assertEquals(
            ParamState.Choice(on = true, value = "high"),
            prepared.pinnedSettings.params[modelKey]?.get("reasoning_effort"),
        )
        assertFalse(isEmptySessionSettings(prepared.pinnedSettings))
        assertTrue(
            sessionSettingsEqual(
                EMPTY_SESSION_SETTINGS.copy(params = mapOf("empty" to emptyMap())),
                EMPTY_SESSION_SETTINGS,
            )
        )
    }
}
