package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import io.github.mistvesper.lemma.NativeGraphicsRule
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.DISABLED_ALPHA
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class LemmaIconButtonTest {

    @get:Rule(order = 0) val nativeGraphics = NativeGraphicsRule()
    @get:Rule(order = 1) val compose = createComposeRule()

    @Test
    fun aDisabledButtonIsDimmed() {
        compose.setContent {
            LemmaTheme {
                Column {
                    for (enabled in listOf(true, false)) {
                        LemmaIconButton(
                            icon = R.drawable.icon_stop,
                            contentDescription = if (enabled) "on" else "off",
                            onClick = {},
                            enabled = enabled,
                            tint = Color.Black,
                        )
                    }
                }
            }
        }

        assertEquals(1f, inkOf("on"), absoluteTolerance = 0.02f)
        assertEquals(DISABLED_ALPHA, inkOf("off"), absoluteTolerance = 0.02f)
    }

    /** How dark the darkest pixel of the button [description] is on its white window. */
    private fun inkOf(description: String): Float {
        val pixels = compose.onNodeWithContentDescription(description).captureToImage().toPixelMap()
        return 1f -
            (0 until pixels.width).minOf { x ->
                (0 until pixels.height).minOf { y -> pixels[x, y].red }
            }
    }
}
