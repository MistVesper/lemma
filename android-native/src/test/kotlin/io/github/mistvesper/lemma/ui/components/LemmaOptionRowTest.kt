package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class LemmaOptionRowTest {

    @get:Rule val compose = createComposeRule()

    private val haptics = mutableListOf<HapticFeedbackType>()
    private val chosen = mutableListOf<String>()

    private fun show(enabled: Boolean) {
        val feedback =
            object : HapticFeedback {
                override fun performHapticFeedback(hapticFeedbackType: HapticFeedbackType) {
                    haptics += hapticFeedbackType
                }
            }
        compose.setContent {
            CompositionLocalProvider(LocalHapticFeedback provides feedback) {
                LemmaTheme {
                    Column {
                        listOf("Light", "Dark").forEachIndexed { index, title ->
                            LemmaOptionRow(
                                title = title,
                                selected = index == 0,
                                index = index,
                                count = 2,
                                onClick = { chosen += title },
                                enabled = enabled,
                            )
                        }
                    }
                }
            }
        }
    }

    @Test
    fun rowsAreRadioButtonsThatTickOnceWhenChosen() {
        show(enabled = true)
        val radio = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton)

        compose.onNodeWithText("Light").assert(radio).assertIsSelected()
        compose
            .onNodeWithText("Dark")
            .assert(radio)
            .assertIsNotSelected()
            .assertIsEnabled()
            .assertHeightIsAtLeast(48.dp)
            .performClick()

        assertEquals(listOf("Dark"), chosen)
        assertEquals(listOf(HapticFeedbackType.TextHandleMove), haptics)
    }

    @Test
    fun disabledRowsKeepTheirSelectionButTakeNoTaps() {
        show(enabled = false)

        compose.onNodeWithText("Light").assertIsSelected().assertIsNotEnabled()
        compose.onNodeWithText("Dark").assertIsNotEnabled().performClick()

        assertEquals(emptyList(), chosen)
        assertEquals(emptyList(), haptics)
    }
}
