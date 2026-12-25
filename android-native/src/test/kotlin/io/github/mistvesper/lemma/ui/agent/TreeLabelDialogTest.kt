package io.github.mistvesper.lemma.ui.agent

import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class TreeLabelDialogTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun theLabelIsFocusedForTyping() {
        val saved = mutableListOf<String>()
        compose.setContent {
            LemmaTheme { TreeLabelDialog(label = null, onSave = { saved += it }, onDismiss = {}) }
        }

        compose.onNode(hasSetTextAction()).assertIsFocused().performTextInput("Plan B")
        compose.onNodeWithText("Save").performClick()

        assertEquals(listOf("Plan B"), saved)
    }
}
