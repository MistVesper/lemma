package io.github.mistvesper.lemma.ui.session

import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class RenameSessionDialogTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun theTitleIsFocusedAndItsViolationKeepsADistanceFromIt() {
        compose.setContent {
            LemmaTheme {
                RenameSessionDialog(
                    title = "Trip",
                    titleError = UiText.Raw("Title is required"),
                    error = null,
                    onSave = {},
                    onDismiss = {},
                )
            }
        }

        val title = compose.onNode(hasSetTextAction()).assertIsFocused().getUnclippedBoundsInRoot()
        val violation = compose.onNodeWithText("Title is required").getUnclippedBoundsInRoot()
        val fieldPadding = 14.dp
        assertTrue(violation.top - title.bottom >= fieldPadding + 4.dp)
    }

    @Test
    fun nothingMoreCanBeSavedWhileASaveRuns() {
        compose.setContent {
            LemmaTheme {
                RenameSessionDialog(
                    title = "Trip",
                    titleError = null,
                    error = null,
                    onSave = {},
                    onDismiss = {},
                    saving = true,
                )
            }
        }

        compose.onNodeWithText("Save").assertIsNotEnabled()
        compose.onNodeWithText("Cancel").assertIsEnabled()
    }
}
