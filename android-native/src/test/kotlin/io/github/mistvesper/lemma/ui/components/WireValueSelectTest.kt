package io.github.mistvesper.lemma.ui.components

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

@RunWith(RobolectricTestRunner::class)
class WireValueSelectTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun selectsChoiceAndUnsetsBackToNull() {
        var selected by mutableStateOf<String?>("high")
        compose.setContent {
            LemmaTheme {
                WireValueSelect(
                    label = "Reasoning effort",
                    value = selected,
                    options =
                        listOf(WireSelectOption("low", "low"), WireSelectOption("high", "high")),
                    unsetLabel = "Not sent",
                    onValueChange = { selected = it },
                )
            }
        }

        compose
            .onNodeWithContentDescription("Reasoning effort: high")
            .assertIsDisplayed()
            .performClick()
        compose.onNodeWithText("low").performClick()
        assertEquals("low", selected)

        compose.onNodeWithContentDescription("Reasoning effort: low").performClick()
        compose.onNodeWithText("Not sent").performClick()
        assertNull(selected)
    }
}
