package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.NativeGraphicsRule
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class MarkdownTableGridTest {

    @get:Rule(order = 0) val nativeGraphics = NativeGraphicsRule()
    @get:Rule(order = 1) val compose = createComposeRule()

    private fun show(markdown: String) {
        compose.setContent {
            LemmaTheme {
                MarkdownChunkView(MarkdownChunk.Prose(0, markdown), Modifier.width(320.dp))
            }
        }
    }

    private fun cell(text: String) =
        compose.onNode(
            SemanticsMatcher("cell '$text'") { node ->
                node.config.getOrNull(SemanticsProperties.Text).orEmpty().any {
                    it.text.trim() == text
                }
            },
            useUnmergedTree = true,
        )

    @Test
    fun aWideTableScrollsWithItsColumnsAlignedAndItsCellsWhole() {
        val names =
            listOf("Provider", "Model name", "Context size", "Input price", "Output", "Note")
        val long = "A sentence that is much longer than one column may ever become in this table"
        show(
            "| ${names.joinToString(" | ")} |\n|${" --- |".repeat(names.size)}\n" +
                "| alpha | beta | gamma | delta | epsilon | $long |"
        )

        cell("Note").assertIsNotDisplayed()
        cell("Note").performScrollTo().assertIsDisplayed()
        for ((header, body) in
            names.zip(listOf("alpha", "beta", "gamma", "delta", "epsilon", long))) {
            assertEquals(cell(header).getBoundsInRoot().left, cell(body).getBoundsInRoot().left)
        }
        val line = cell("alpha").getBoundsInRoot().let { it.bottom - it.top }
        val wrapped = cell(long).getBoundsInRoot().let { it.bottom - it.top }
        assertTrue(wrapped > line * 2, "$wrapped is no taller than $line")
    }

    @Test
    fun aWideTableFadesIntoTheSurfaceBehindIt() {
        val cells = (1..6).joinToString(" | ") { "A wide cell $it" }
        compose.setContent {
            LemmaTheme(darkTheme = false) {
                MarkdownChunkView(
                    chunk =
                        MarkdownChunk.Prose(0, "| $cells |\n|${" --- |".repeat(6)}\n| $cells |"),
                    modifier = Modifier.width(320.dp).testTag("table"),
                    containerColor = Color.Red,
                )
            }
        }

        val pixels = compose.onNodeWithTag("table").captureToImage().toPixelMap()
        val nearEnd = pixels[pixels.width - 3, pixels.height * 3 / 4]
        assertTrue(nearEnd.red > 0.9f && nearEnd.green < 0.2f, "$nearEnd")
    }

    @Test
    fun aNarrowTableFillsThePageWithoutScrolling() {
        show("| A | B |\n| --- | --- |\n| one | two |")

        compose
            .onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.CollectionInfo), true)
            .getBoundsInRoot()
            .let { assertEquals(320.dp, it.right - it.left) }
        cell("two").assertIsDisplayed()
    }

    @Test
    fun columnsKeepTheirLimitsAndShareTheSpareWidth() {
        val limits = 50..200

        assertEquals(listOf(50, 120, 200), columnWidths(listOf(10, 120, 900), limits, 300))
        assertEquals(listOf(100, 300), columnWidths(listOf(50, 150), limits, 400))
        assertEquals(listOf(60, 340), columnWidths(listOf(60, 900), limits, 400))
        assertEquals(400, columnWidths(listOf(70, 71, 73), limits, 400).sum())
    }
}
