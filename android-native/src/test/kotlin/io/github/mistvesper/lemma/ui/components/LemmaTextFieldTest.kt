package io.github.mistvesper.lemma.ui.components

import android.app.UiModeManager
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.NativeGraphicsRule
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.DarkLemmaColorScheme
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.GraphicsMode

private const val HINT = "Name"

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class LemmaTextFieldTest {

    @get:Rule(order = 0) val nativeGraphics = NativeGraphicsRule()
    @get:Rule(order = 1) val compose = createComposeRule()

    private val colors = DarkLemmaColorScheme

    private fun show(content: @Composable () -> Unit) {
        compose.setContent { LemmaTheme(darkTheme = true) { Column { content() } } }
    }

    /** The pixels of the only control in the window, which starts at the top start corner. */
    private fun pixels(): PixelMap = compose.onRoot().captureToImage().toPixelMap()

    /** The color on the top edge of the control. */
    private fun edge() = pixels().let { it[it.width / 2, 0] }

    /** The color between the top edge of a field and its text. */
    private fun fill() = pixels().let { it[it.width / 2, 6] }

    private fun setContrast(contrast: Float) {
        val uiMode = RuntimeEnvironment.getApplication().getSystemService(UiModeManager::class.java)
        compose.runOnIdle { shadowOf(uiMode).setContrast(contrast) }
    }

    @Test
    fun aFieldHasNoBorderAndChangesItsFillWhileFocused() {
        show { LemmaTextField(value = "", onValueChange = {}, placeholder = HINT) }
        assertEquals(colors.fill, fill())
        assertEquals(colors.fill, edge())

        compose.onNodeWithText(HINT).performClick()
        assertEquals(colors.hover, fill())
        assertEquals(colors.hover, edge())
    }

    @Test
    fun anInvalidFieldHasADangerBorder() {
        show { LemmaTextField(value = "", onValueChange = {}, placeholder = HINT, isError = true) }

        assertEquals(colors.danger, edge())
        assertEquals(colors.fill, fill())
    }

    @Test
    fun aFocusedFieldGainsAndLosesItsOutlineWithTheContrastSetting() {
        show { LemmaTextField(value = "", onValueChange = {}, placeholder = HINT) }
        setContrast(0.5f)
        assertEquals(colors.fill, edge())

        compose.onNodeWithText(HINT).performClick()
        assertEquals(colors.text, edge())

        setContrast(0f)
        assertEquals(colors.hover, edge())
    }

    @Test
    fun theMessageInputKeepsItsBorderUntilTheContrastIsRaised() {
        val focusRequester = FocusRequester()
        show {
            LemmaInput(
                value = "",
                onValueChange = {},
                placeholder = HINT,
                actionIcon = R.drawable.icon_arrow_up,
                actionDescription = "Send",
                actionEnabled = false,
                onAction = {},
                focusRequester = focusRequester,
                overlay = null,
                header = {},
            ) {}
        }
        assertEquals(colors.border, edge())

        compose.onNodeWithText(HINT).performClick()
        assertEquals(colors.border, edge())

        setContrast(0.5f)
        assertEquals(colors.text, edge())
    }
}
