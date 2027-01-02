package io.github.mistvesper.lemma.ui.components

import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
class WireValueSelectTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun selectsChoiceAndUnsetsBackToNull() {
        var selected by mutableStateOf<String?>("xhigh")
        compose.setContent {
            LemmaTheme {
                WireValueSelect(
                    label = "Reasoning effort",
                    value = selected,
                    options =
                        listOf("low", "xhigh").map {
                            WireSelectOption(it, wireOptionText("reasoning_effort", it))
                        },
                    unsetLabel = "Not sent",
                    onValueChange = { selected = it },
                )
            }
        }

        compose
            .onNodeWithContentDescription("Reasoning effort: Extra high xhigh")
            .assertIsDisplayed()
            .performClick()
        compose.onNodeWithText("low").performClick()
        assertEquals("low", selected)

        compose.onNodeWithContentDescription("Reasoning effort: low").performClick()
        compose.onNodeWithText("Not sent").performClick()
        assertNull(selected)
    }

    @Test
    @Config(qualifiers = "zh")
    fun namesOptionsBeforeTheirWireValue() {
        val texts = mutableListOf<String>()
        compose.setContent {
            LemmaTheme {
                val options =
                    listOf(
                        wireOptionText("thinking_level", "LOW"),
                        wireOptionText("tool_choice", "none"),
                        wireOptionText("reasoning_effort", "none"),
                        wireOptionText("reasoning_effort", "ultra"),
                    )
                SideEffect { texts += options.map { it.text } }
            }
        }

        compose.runOnIdle {
            assertEquals(listOf("低 LOW", "禁用 none", "关闭 none", "ultra"), texts.take(4))
        }
    }
}
