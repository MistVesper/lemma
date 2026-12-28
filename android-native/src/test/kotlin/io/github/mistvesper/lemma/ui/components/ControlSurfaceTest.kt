package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.HoverInteraction
import androidx.compose.foundation.interaction.Interaction
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.NativeGraphicsRule
import io.github.mistvesper.lemma.theme.DarkLemmaColorScheme
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ControlSurfaceTest {

    @get:Rule(order = 0) val nativeGraphics = NativeGraphicsRule()
    @get:Rule(order = 1) val compose = createComposeRule()

    private val colors = DarkLemmaColorScheme
    private val source = MutableInteractionSource()

    private fun fillAfter(interaction: Interaction) = compose.run {
        runOnIdle { source.tryEmit(interaction) }
        fill()
    }

    private fun fill() =
        compose.onNodeWithTag("control").captureToImage().toPixelMap().let {
            it[it.width / 2, it.height / 2]
        }

    @Test
    fun theFillStepsUpWhileHoveredFocusedAndPressed() {
        compose.setContent {
            LemmaTheme(darkTheme = true) {
                Box(
                    Modifier.size(48.dp)
                        .testTag("control")
                        .controlSurface(source, LemmaTheme.shapes.md)
                )
            }
        }
        val hover = HoverInteraction.Enter()
        val focus = FocusInteraction.Focus()
        val press = PressInteraction.Press(Offset.Zero)

        assertEquals(colors.fill, fill())
        assertEquals(colors.hover, fillAfter(hover))
        assertEquals(colors.fill, fillAfter(HoverInteraction.Exit(hover)))
        assertEquals(colors.hover, fillAfter(focus))
        assertEquals(colors.selected, fillAfter(press))
        assertEquals(colors.hover, fillAfter(PressInteraction.Release(press)))
        assertEquals(colors.fill, fillAfter(FocusInteraction.Unfocus(focus)))
    }
}
