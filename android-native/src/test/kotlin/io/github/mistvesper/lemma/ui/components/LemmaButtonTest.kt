package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTouchInput
import io.github.mistvesper.lemma.NativeGraphicsRule
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.LightLemmaColorScheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

private const val LABEL = "Save"

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class LemmaButtonTest {

    @get:Rule(order = 0) val nativeGraphics = NativeGraphicsRule()
    @get:Rule(order = 1) val compose = createComposeRule()

    private val colors = LightLemmaColorScheme
    private var clicks = 0

    private fun show(variant: LemmaButtonVariant, enabled: Boolean) {
        compose.setContent {
            LemmaTheme(darkTheme = false) {
                Box(Modifier.background(Color.Red)) {
                    LemmaButton(LABEL, { clicks++ }, variant = variant, enabled = enabled)
                }
            }
        }
    }

    private fun pixel(x: Int, y: Int) =
        compose.onNodeWithText(LABEL).captureToImage().toPixelMap()[x, y]

    @Test
    fun theCornersWidenWhileTheButtonIsPressed() {
        show(LemmaButtonVariant.Secondary, enabled = true)
        assertEquals(colors.fill, pixel(4, 4))

        compose.onNodeWithText(LABEL).performTouchInput { down(center) }
        assertEquals(Color.Red, pixel(4, 4))

        compose.onNodeWithText(LABEL).performTouchInput { up() }
        assertNotEquals(Color.Red, pixel(4, 4))
        assertEquals(1, clicks)
    }

    @Test
    fun aDisabledPrimaryButtonTakesTheRestingFill() {
        show(LemmaButtonVariant.Primary, enabled = false)

        assertEquals(colors.fill, pixel(24, 4))
    }
}
