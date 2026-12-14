package io.github.mistvesper.lemma.ui.components

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class LemmaMarkdownTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun splitMarkdownChunksSplitsProseClosedFencesUnclosedFencesAndTildes() {
        assertEquals(emptyList(), splitMarkdownChunks(""))

        val content =
            """
            Intro line 1
            Intro line 2

            ```kotlin
            val a = 1
            ``
            ```

            ~~~
            tilde code
            ~~~

            ``not-a-fence
            ```bad`info

            ```python
            def open():
            """
                .trimIndent()

        assertEquals(
            listOf(
                MarkdownChunk.Prose(0, "Intro line 1\nIntro line 2"),
                MarkdownChunk.CodeFence(1, "val a = 1\n``", "kotlin", closed = true),
                MarkdownChunk.CodeFence(2, "tilde code", null, closed = true),
                MarkdownChunk.Prose(3, "``not-a-fence\n```bad`info"),
                MarkdownChunk.CodeFence(4, "def open():", "python", closed = false),
            ),
            splitMarkdownChunks(content),
        )
        assertEquals(listOf("a\nb", "c"), splitLineChunks("a\nb\nc", chunkSize = 2))
    }

    @Test
    fun codeFenceRendersOnlyItsOwnCodeAndOpensWithChunkIndex() {
        val firstCode = "val first = 1"
        val secondCode = "val second = 2"
        val content =
            """
            Before the fences.

            ```kotlin
            $firstCode
            ```

            Between the fences.

            ```
            $secondCode
            ```

            After the fences.
            """
                .trimIndent()
        val opened = mutableListOf<Triple<Int, String, String?>>()

        compose.setContent {
            LemmaMarkdown(content) { index, code, lang -> opened += Triple(index, code, lang) }
        }
        compose.waitUntil {
            compose.onAllNodesWithText("Before the fences.").fetchSemanticsNodes().isNotEmpty() &&
                compose
                    .onAllNodesWithText("Between the fences.")
                    .fetchSemanticsNodes()
                    .isNotEmpty() &&
                compose.onAllNodesWithText("After the fences.").fetchSemanticsNodes().isNotEmpty()
        }

        compose.onNodeWithText(firstCode, substring = true).assertExists()
        compose.onNodeWithText(secondCode, substring = true).assertExists()
        compose.onNodeWithText("Before the fences.").assertExists()
        compose.onNodeWithText("Between the fences.").assertExists()
        compose.onNodeWithText("After the fences.").assertExists()
        compose
            .onNode(
                hasText(firstCode, substring = true) and
                    hasText("Before the fences.", substring = true)
            )
            .assertDoesNotExist()
        compose
            .onNode(hasText(firstCode, substring = true) and hasText(secondCode, substring = true))
            .assertDoesNotExist()

        compose.onAllNodesWithText("Open")[0].performClick()
        compose.onAllNodesWithText("Open")[1].performClick()
        assertEquals(
            listOf(Triple(1, firstCode, "kotlin"), Triple(3, secondCode, null)),
            opened,
        )
    }

    @Test
    fun unclosedTrailingFenceRendersPlainMonospaceWithoutCrashing() {
        compose.setContent { LemmaMarkdown("Streaming:\n\n```rust\nfn main() {") }
        compose.waitUntil {
            compose.onAllNodesWithText("Streaming:").fetchSemanticsNodes().isNotEmpty()
        }

        compose.onNodeWithText("fn main() {", substring = true).assertExists()
    }

    @Test
    fun anIndentedCodeBlockRendersAsCode() {
        compose.setContent { LemmaMarkdown("Run this:\n\n    ./gradlew check\n\nThen wait.") }
        compose.waitUntil {
            compose.onAllNodesWithText("Then wait.").fetchSemanticsNodes().isNotEmpty()
        }

        compose.onNodeWithText("./gradlew check", substring = true).assertExists()
        compose.onNodeWithText("Open").assertDoesNotExist()
    }

    @Test
    fun aTableShowsItsHeaderAndEveryRow() {
        compose.setContent {
            LemmaMarkdown("| Name | Count |\n| --- | --- |\n| apples | 3 |\n| pears | 12 |\n\nEnd.")
        }
        compose.waitUntil {
            compose.onAllNodesWithText("End.").fetchSemanticsNodes().isNotEmpty() &&
                compose.onAllNodes(hasTrimmedText("Name")).fetchSemanticsNodes().isNotEmpty()
        }

        for (cell in listOf("Name", "Count", "apples", "3", "pears", "12")) {
            compose.onNode(hasTrimmedText(cell)).assertExists()
        }
    }

    private fun hasTrimmedText(text: String) =
        SemanticsMatcher("text trimmed is '$text'") { node ->
            node.config.getOrNull(SemanticsProperties.Text).orEmpty().any { it.text.trim() == text }
        }

    @Test
    fun aQuoteShowsItsParagraphs() {
        compose.setContent { LemmaMarkdown("> First thought\n>\n> Second thought\n\nEnd.") }
        compose.waitUntil {
            compose.onAllNodesWithText("End.").fetchSemanticsNodes().isNotEmpty() &&
                compose.onAllNodesWithText("First thought").fetchSemanticsNodes().isNotEmpty()
        }

        compose.onNodeWithText("First thought").assertExists()
        compose.onNodeWithText("Second thought").assertExists()
    }
}
