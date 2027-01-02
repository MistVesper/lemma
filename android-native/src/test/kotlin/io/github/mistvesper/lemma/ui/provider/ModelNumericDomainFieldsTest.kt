package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class ModelNumericDomainFieldsTest {

    @get:Rule val compose = createComposeRule()

    private lateinit var focusManager: FocusManager
    private val changes = mutableListOf<ParamDomain>()
    private var shown by mutableStateOf(true)

    private fun show(content: @Composable ((ParamSpec) -> Unit) -> Unit) {
        compose.setContent {
            LemmaTheme {
                focusManager = LocalFocusManager.current
                Column { if (shown) content { changes += it.domain } }
            }
        }
    }

    private fun showIntRange(initial: ParamDomain.IntRange) {
        var domain by mutableStateOf(initial)
        show { onChange ->
            IntRangeDomainFields(
                key = "thinking_budget_tokens",
                domain = domain,
                template = initial,
                onChange = {
                    domain = it.domain as ParamDomain.IntRange
                    onChange(it)
                },
            )
        }
    }

    private fun field(index: Int) = compose.onAllNodes(hasSetTextAction())[index]

    private fun blur() = compose.runOnIdle { focusManager.clearFocus() }

    private fun assertOrder(vararg labels: String) {
        val tops = labels.map { compose.onNodeWithText(it).getBoundsInRoot().top }
        assertEquals(tops.sorted(), tops, labels.joinToString())
    }

    @Test
    fun typingAboveTheMinimumIsLeftAloneUntilTheFocusLeaves() {
        showIntRange(ParamDomain.IntRange(1024L, 32_000L, null))
        assertOrder("Default", "Minimum", "Maximum")

        var typed = ""
        for (digit in "4096") {
            field(DEFAULT).performTextInput(digit.toString())
            typed += digit
            field(DEFAULT).assert(hasText(typed))
        }
        compose.runOnIdle { assertTrue(changes.isEmpty(), "$changes") }

        blur()
        compose.runOnIdle {
            assertEquals<List<ParamDomain>>(
                listOf(ParamDomain.IntRange(1024L, 32_000L, 4096L)),
                changes,
            )
        }
    }

    @Test
    fun leavingAFieldClampsItsNumberToTheBounds() {
        showIntRange(ParamDomain.IntRange(1024L, 32_000L, null))

        field(DEFAULT).performTextInput("5")
        blur()
        field(DEFAULT).assert(hasText("1024"))
        field(DEFAULT).performTextReplacement("99999")
        field(DEFAULT).performImeAction()
        field(DEFAULT).assert(hasText("32000"))
        field(MINIMUM).performTextReplacement("40000")
        blur()
        field(MINIMUM).assert(hasText("32000"))

        compose.runOnIdle {
            assertEquals(ParamDomain.IntRange(32_000L, 32_000L, 32_000L), changes.last())
        }
    }

    @Test
    fun emptyOptionalNumbersUnsetAndTheMinimumFallsBackToTheCatalog() {
        showIntRange(ParamDomain.IntRange(1024L, 32_000L, 2048L))

        field(DEFAULT).performTextClearance()
        blur()
        field(MINIMUM).performTextReplacement("2000")
        blur()
        field(MINIMUM).performTextClearance()
        blur()
        field(MAXIMUM).performTextClearance()
        blur()

        compose.runOnIdle {
            assertEquals(ParamDomain.IntRange(1024L, null, null), changes.last())
        }
        compose.onAllNodesWithText("No limit").assertCountEquals(1)
    }

    @Test
    fun aFieldThatGoesAwayCommitsItsNumber() {
        showIntRange(ParamDomain.IntRange(1L, null, null))
        assertOrder("Default", "Upper limit")
        compose.onNodeWithText("Minimum").assertDoesNotExist()

        field(1).performTextInput("8192")
        compose.runOnIdle { shown = false }

        compose.runOnIdle {
            assertEquals<List<ParamDomain>>(
                listOf(ParamDomain.IntRange(1L, 8192L, null)),
                changes,
            )
        }
    }

    @Test
    fun anUnboundedIntegerOnlyShowsItsDefaultAndTakesNegativeNumbers() {
        showIntRange(ParamDomain.IntRange(null, null, null))

        compose.onAllNodes(hasSetTextAction()).assertCountEquals(1)
        field(DEFAULT).performTextInput("-7x")
        blur()

        compose.runOnIdle {
            assertEquals(ParamDomain.IntRange(null, null, -7L), changes.last())
        }
    }

    @Test
    fun decimalBoundsClampAndKeepTheirNumberWhenCleared() {
        val template = ParamDomain.FloatRange(0.0, 2.0, null)
        var domain by mutableStateOf(template)
        show { onChange ->
            FloatRangeDomainFields(
                key = "temperature",
                domain = domain,
                template = template,
                onChange = {
                    domain = it.domain as ParamDomain.FloatRange
                    onChange(it)
                },
            )
        }
        assertOrder("Default", "Minimum", "Maximum")

        field(MAXIMUM).performTextReplacement("1.5")
        blur()
        field(DEFAULT).performTextInput("-1.75")
        field(DEFAULT).assert(hasText("1.75"))
        blur()
        field(DEFAULT).assert(hasText("1.5"))
        field(MINIMUM).performTextClearance()
        blur()
        field(MINIMUM).assert(hasText("0.0"))

        compose.runOnIdle {
            assertEquals(ParamDomain.FloatRange(0.0, 1.5, 1.5), changes.last())
        }
    }

    @Test
    fun aClearedListLengthRestoresItsNumber() {
        var domain by mutableStateOf(ParamDomain.StringList(4))
        show { onChange ->
            StringListDomainFields(
                key = "stop",
                domain = domain,
                onChange = {
                    domain = it.domain as ParamDomain.StringList
                    onChange(it)
                },
            )
        }

        field(DEFAULT).performTextClearance()
        blur()
        field(DEFAULT).assert(hasText("4"))
        field(DEFAULT).performTextReplacement("0")
        blur()
        field(DEFAULT).assert(hasText("1"))

        compose.runOnIdle {
            assertEquals<List<ParamDomain>>(listOf(ParamDomain.StringList(1)), changes)
        }
    }

    private companion object {
        const val DEFAULT = 0
        const val MINIMUM = 1
        const val MAXIMUM = 2
    }
}
