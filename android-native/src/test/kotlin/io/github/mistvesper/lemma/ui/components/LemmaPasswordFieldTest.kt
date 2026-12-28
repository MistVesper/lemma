package io.github.mistvesper.lemma.ui.components

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.text.TextLayoutResult
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private const val PASSWORD = "password-1"

@RunWith(RobolectricTestRunner::class)
class LemmaPasswordFieldTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun theEyeToggleShowsAndMasksThePassword() {
        compose.setContent {
            LemmaTheme {
                LemmaPasswordField(value = PASSWORD, onValueChange = {}, placeholder = "Password")
            }
        }
        val field = compose.onNode(hasSetTextAction())
        val masked = "\u2022".repeat(PASSWORD.length)

        field.assert(SemanticsMatcher.expectValue(SemanticsProperties.Password, Unit))
        assertEquals(masked, field.shownText())
        compose.onNodeWithContentDescription("Show").performClick()
        assertEquals(PASSWORD, field.shownText())
        compose.onNodeWithContentDescription("Hide").performClick()
        assertEquals(masked, field.shownText())
    }

    @Test
    fun imeDoneClearsFocusAndCallsOnDoneOnce() {
        var doneCalls = 0
        compose.setContent {
            LemmaTheme {
                LemmaPasswordField(
                    value = PASSWORD,
                    onValueChange = {},
                    placeholder = "Password",
                    onDone = { doneCalls++ },
                )
            }
        }
        val field = compose.onNode(hasSetTextAction())

        field.performClick()
        field.assertIsFocused()
        field.performImeAction()

        field.assertIsNotFocused()
        assertEquals(1, doneCalls)
    }
}

private fun SemanticsNodeInteraction.shownText(): String {
    val layouts = mutableListOf<TextLayoutResult>()
    performSemanticsAction(SemanticsActions.GetTextLayoutResult) { assertTrue(it(layouts)) }
    return layouts.single().layoutInput.text.text
}
