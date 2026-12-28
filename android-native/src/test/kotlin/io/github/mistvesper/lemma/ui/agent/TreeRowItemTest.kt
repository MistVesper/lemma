package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.NativeGraphicsRule
import io.github.mistvesper.lemma.surface.TreeRail
import io.github.mistvesper.lemma.surface.TreeRow
import io.github.mistvesper.lemma.surface.TreeRowKind
import io.github.mistvesper.lemma.surface.TreeTitle
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.LightLemmaColorScheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val PIXELS_PER_DP = 2

/** Rail columns are centered 14, 30, and 46 dp from the start. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w320dp-h640dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class TreeRowItemTest {

    @get:Rule(order = 0) val nativeGraphics = NativeGraphicsRule()
    @get:Rule(order = 1) val compose = createComposeRule()

    private val colors = LightLemmaColorScheme
    private val haptics = mutableListOf<HapticFeedbackType>()

    private fun row(
        vararg rails: TreeRail,
        kind: TreeRowKind = TreeRowKind.QUESTION,
        hasTopSpine: Boolean = false,
        onPath: Boolean = false,
        isLeaf: Boolean = false,
    ) =
        TreeRow(
            id = "row",
            kind = kind,
            title = TreeTitle.Text("row"),
            label = null,
            model = null,
            createdAt = 0L,
            rails = rails.toList(),
            hasTopSpine = hasTopSpine,
            onPath = onPath,
            isLeaf = isLeaf,
        )

    private fun show(vararg rows: Pair<String, TreeRow>, showLines: Boolean = true) {
        val feedback =
            object : HapticFeedback {
                override fun performHapticFeedback(hapticFeedbackType: HapticFeedbackType) {
                    haptics += hapticFeedbackType
                }
            }
        compose.setContent {
            CompositionLocalProvider(LocalHapticFeedback provides feedback) {
                LemmaTheme(darkTheme = false) {
                    Column(Modifier.width(300.dp).background(colors.surface)) {
                        for ((title, row) in rows) TreeRowItem(row, title, {}, {}, showLines)
                    }
                }
            }
        }
    }

    private fun pixelsOf(title: String): PixelMap =
        compose.onNodeWithText(title).captureToImage().toPixelMap()

    /** Whether [color] shows [x] and [y] dp from the top start of these pixels. */
    private fun PixelMap.shows(color: Color, x: Int, y: Int): Boolean =
        this[x * PIXELS_PER_DP, y * PIXELS_PER_DP] == color

    @Test
    fun railsJoinTheRowsOfAForkInTheOutlineColor() {
        show("fork" to row(TreeRail.BAR, TreeRail.TEE), "blank" to row(TreeRail.EMPTY))

        val fork = pixelsOf("fork")
        for (y in listOf(2, 46)) {
            assertTrue(fork.shows(colors.outline, x = 14, y = y))
            assertTrue(fork.shows(colors.outline, x = 30, y = y))
        }
        assertTrue(fork.shows(colors.outline, x = 38, y = 24), "the tee reaches the node")
        assertFalse(fork.shows(colors.outline, x = 20, y = 24), "the bar passes by")
        assertFalse(pixelsOf("blank").shows(colors.outline, x = 14, y = 2))
    }

    @Test
    fun aRowWithoutLinesIsANodeAtTheStart() {
        show("row" to row(TreeRail.BAR, TreeRail.TEE, hasTopSpine = true), showLines = false)

        val pixels = pixelsOf("row")
        assertTrue(pixels.shows(colors.textTertiary, x = 14, y = 24))
        for (x in listOf(14, 30, 46)) assertTrue(pixels.shows(colors.surface, x = x, y = 2))
        assertEquals(28.dp, titleStart("row"))
    }

    @Test
    fun leavingRowsOutOfTheTreeDropsItsLinesAndIndent() {
        compose.setContent {
            LemmaTheme(darkTheme = false) {
                SessionTreeSheet(
                    rows = listOf(row(TreeRail.TEE)),
                    pathCount = 1,
                    navigable = false,
                    labelable = false,
                    onSelect = {},
                    onSaveLabel = { _, _ -> },
                    onDismiss = {},
                )
            }
        }
        val nested = titleStart("row")

        compose.onNodeWithText("Questions").performClick()
        assertEquals(nested - 16.dp, titleStart("row"))
        compose.onNodeWithText("All").performClick()
        assertEquals(nested, titleStart("row"))
        compose.onNode(hasSetTextAction()).performTextInput("ro")
        assertEquals(nested - 16.dp, titleStart("row"))
    }

    private fun titleStart(title: String): Dp =
        compose.onNodeWithText(title, useUnmergedTree = true).getBoundsInRoot().left

    @Test
    fun theSpineOfTheShownPathIsInTheBrandColorUntilItsLeaf() {
        show(
            "shown" to row(hasTopSpine = true, onPath = true),
            "leaf" to row(hasTopSpine = true, onPath = true, isLeaf = true),
            "other" to row(hasTopSpine = true),
        )

        assertTrue(pixelsOf("shown").shows(colors.brand, x = 14, y = 2))
        assertTrue(pixelsOf("shown").shows(colors.brand, x = 14, y = 46))
        assertTrue(pixelsOf("leaf").shows(colors.brand, x = 14, y = 2))
        assertFalse(pixelsOf("leaf").shows(colors.brand, x = 14, y = 46))
        assertTrue(pixelsOf("leaf").shows(colors.completion, x = 14, y = 24))
        assertTrue(pixelsOf("other").shows(colors.outline, x = 14, y = 46))
    }

    @Test
    fun aQuestionIsADotAndAnAnswerARing() {
        show(
            "question" to row(onPath = true),
            "answer" to row(kind = TreeRowKind.ANSWER, onPath = true),
            "end" to row(isLeaf = true),
        )

        assertTrue(pixelsOf("question").shows(colors.brand, x = 14, y = 24))
        assertTrue(pixelsOf("answer").shows(colors.surface, x = 14, y = 24))
        assertTrue(pixelsOf("end").shows(colors.textTertiary, x = 14, y = 24))
    }

    @Test
    fun aRowIsTallEnoughToTouchAndALongPressVibratesOnce() {
        show("row" to row())

        compose.onNodeWithText("row").assertHeightIsEqualTo(48.dp)
        compose.onNodeWithText("row").performTouchInput { longClick() }
        assertEquals(listOf(HapticFeedbackType.LongPress), haptics)
    }

    @Test
    fun titlesLoseTheMarksTheyStartWith() {
        val titles =
            mapOf(
                "## Plan" to "Plan",
                "**Short** answer" to "Short answer",
                "### **Both** kinds" to "Both kinds",
                "**Cut off by the pre" to "Cut off by the pre",
                "*.kt and *.md" to "*.kt and *.md",
                "**/*.kt" to "**/*.kt",
                "#297 is open" to "#297 is open",
                "2 * 3 * 4" to "2 * 3 * 4",
            )

        assertEquals(titles, titles.mapValues { (raw) -> plainTreeTitle(raw) })
    }
}
