package io.github.mistvesper.lemma.ui.components

import androidx.compose.ui.graphics.luminance
import dev.snipme.highlights.model.SyntaxLanguage
import io.github.mistvesper.lemma.theme.DarkLemmaColorScheme
import io.github.mistvesper.lemma.theme.LightLemmaColorScheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class CodeHighlightTest {

    @Test
    fun fenceNamesPickTheirGrammarAndOthersTheDefault() {
        assertEquals(
            listOf(
                SyntaxLanguage.SHELL,
                SyntaxLanguage.KOTLIN,
                SyntaxLanguage.DEFAULT,
                SyntaxLanguage.DEFAULT,
            ),
            listOf(" Bash ", "kotlin", "brainfuck", null).map(::syntaxLanguage),
        )
    }

    @Test
    fun tokensAreColoredAndTheTextIsKept() {
        val highlighted = highlightCode("val answer = 42", "kotlin", dark = false)

        assertEquals("val answer = 42", highlighted.text)
        assertTrue(highlighted.spanStyles.isNotEmpty())
    }

    @Test
    fun commentsStayReadableOnTheCodeSurfaceOfBothThemes() {
        val surfaces =
            mapOf(false to LightLemmaColorScheme.surface, true to DarkLemmaColorScheme.surface)
        for ((dark, surface) in surfaces) {
            for (comment in listOf("// line", "/* block */")) {
                val spans = highlightCode("$comment\n", "kotlin", dark).spanStyles
                val color = spans.first { it.start == 0 }.item.color
                val (low, high) = listOf(color.luminance(), surface.luminance()).sorted()

                assertTrue((high + 0.05f) / (low + 0.05f) >= 4.5f, "$comment, dark = $dark")
            }
        }
    }
}
