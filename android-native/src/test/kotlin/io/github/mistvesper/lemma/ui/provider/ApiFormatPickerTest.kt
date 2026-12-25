package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.isSelectable
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.client.SUPPORTED_API_FORMATS
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w411dp-h891dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ApiFormatPickerTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun everyFormatStaysWideEnoughToTapOnAPhone() {
        compose.setContent {
            LemmaTheme {
                ApiFormatPicker(
                    apiFormat = SUPPORTED_API_FORMATS.first(),
                    options = SUPPORTED_API_FORMATS,
                    onSelect = {},
                    modifier = Modifier.padding(horizontal = 16.dp),
                )
            }
        }

        val chips = compose.onAllNodes(isSelectable())
        chips.assertCountEquals(4)
        repeat(4) { index -> chips[index].assertIsDisplayed().assertWidthIsAtLeast(48.dp) }
    }
}
