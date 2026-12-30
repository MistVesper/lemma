package io.github.mistvesper.lemma.ui.agent

import android.content.ActivityNotFoundException
import android.content.ClipboardManager
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.core.WebSearchSource
import io.github.mistvesper.lemma.surface.StepDetail
import io.github.mistvesper.lemma.surface.StepLabel
import io.github.mistvesper.lemma.surface.WebDetail
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.shadows.ShadowToast

@RunWith(RobolectricTestRunner::class)
class StepDetailSheetTest {

    @get:Rule val compose = createComposeRule()

    private fun show(detail: StepDetail?) {
        compose.setContent {
            LemmaTheme {
                StepDetailSheet(
                    step = stepViewOf(StepLabel.Shell, "ls"),
                    detail = detail,
                    onDismiss = {},
                )
            }
        }
    }

    @Test
    fun commandOutputCopiesWhole() {
        val output = (1..400).joinToString("\n") { "line $it" }
        show(StepDetail.Output(output))

        compose.onNodeWithContentDescription("Copy").performClick()

        compose.onNodeWithContentDescription("Copied").assertIsDisplayed()
        val clipboard =
            RuntimeEnvironment.getApplication().getSystemService(ClipboardManager::class.java)
        assertEquals(output, clipboard.primaryClip?.getItemAt(0)?.text.toString())
    }

    @Test
    fun emptyOutputOffersNoCopy() {
        show(StepDetail.Output(""))

        compose.onNodeWithText("Step details").assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy").assertDoesNotExist()
    }

    @Test
    fun aStepWithoutItsDetailYetShowsWhatItRuns() {
        show(null)

        compose.onNodeWithText("ls").assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy").assertDoesNotExist()
    }

    @Test
    fun openUriSafelyAllowsOnlyHttpAndHttpsAndReportsHandlerFailures() {
        val opened = mutableListOf<String>()
        val recording =
            object : UriHandler {
                override fun openUri(uri: String) {
                    opened += uri
                }
            }

        assertTrue(openUriSafely(recording, "https://rust-lang.org"))
        assertTrue(openUriSafely(recording, "HTTP://example.com/docs"))
        assertFalse(openUriSafely(recording, "javascript:alert(1)"))
        assertFalse(openUriSafely(recording, "file:///etc/passwd"))
        assertFalse(openUriSafely(recording, "not a uri"))
        assertFalse(openUriSafely(recording, "https://"))
        assertFalse(openUriSafely(recording, "http:opaque"))
        assertEquals(listOf("https://rust-lang.org", "HTTP://example.com/docs"), opened)

        val missingBrowser =
            object : UriHandler {
                override fun openUri(uri: String) {
                    throw ActivityNotFoundException(uri)
                }
            }
        val badArg =
            object : UriHandler {
                override fun openUri(uri: String) {
                    throw IllegalArgumentException(uri)
                }
            }
        assertFalse(openUriSafely(missingBrowser, "https://rust-lang.org"))
        assertFalse(openUriSafely(badArg, "https://rust-lang.org"))
    }

    @Test
    fun tappingARejectedOrUnhandledWebSourceShowsAToast() {
        val missingBrowser =
            object : UriHandler {
                override fun openUri(uri: String) {
                    throw ActivityNotFoundException(uri)
                }
            }
        val sources =
            listOf(
                WebSearchSource("Script", "javascript:alert(1)", ""),
                WebSearchSource("Docs", "https://example.com", ""),
            )
        compose.setContent {
            CompositionLocalProvider(LocalUriHandler provides missingBrowser) {
                LemmaTheme {
                    StepDetailSheet(
                        step = stepViewOf(StepLabel.Search, "example"),
                        detail = StepDetail.Web(WebDetail(note = null, sources = sources)),
                        onDismiss = {},
                    )
                }
            }
        }

        compose.onNodeWithText("Script").performClick()
        assertEquals("Internal error", ShadowToast.getTextOfLatestToast())

        ShadowToast.reset()
        compose.onNodeWithText("Docs").performClick()
        assertEquals("Internal error", ShadowToast.getTextOfLatestToast())
    }
}
