package io.github.mistvesper.lemma.ui.agent

import android.content.ClipboardManager
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.Clipboard
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaSnackbarHost
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class FailureSnackbarTest {

    @get:Rule val compose = createComposeRule()

    private fun fakeClipboard(onSet: (ClipEntry?) -> Unit): Clipboard =
        object : Clipboard {
            @Deprecated("Overrides deprecated Clipboard.nativeClipboard")
            override val nativeClipboard: ClipboardManager
                get() =
                    RuntimeEnvironment.getApplication()
                        .getSystemService(ClipboardManager::class.java)

            override suspend fun getClipEntry(): ClipEntry? = null

            override suspend fun setClipEntry(clipEntry: ClipEntry?) {
                onSet(clipEntry)
            }
        }

    @Test
    fun aFailedDetailCopyShowsCopyFailedInTheSnackbar() {
        val failing = fakeClipboard { throw SecurityException("denied") }
        var dismissed = 0
        compose.mainClock.autoAdvance = false
        compose.setContent {
            CompositionLocalProvider(LocalClipboard provides failing) {
                LemmaTheme {
                    val snackbar = remember { SnackbarHostState() }
                    FailureSnackbar(
                        notice = FailureNotice(UiText.Raw("Internal error"), detail = "trace-1"),
                        snackbar = snackbar,
                        onDismiss = { dismissed++ },
                    )
                    LemmaSnackbarHost(snackbar = snackbar, contentColor = LemmaTheme.colors.danger)
                }
            }
        }

        compose.mainClock.advanceTimeByFrame()
        compose.onNodeWithText("Internal error").assertIsDisplayed()
        compose.onNodeWithText("Copy details").performClick()
        compose.mainClock.advanceTimeByFrame()

        compose.onNodeWithText("Copy failed").assertIsDisplayed()
        assertEquals(0, dismissed)
        compose.mainClock.advanceTimeBy(5_000L)
        compose.mainClock.advanceTimeByFrame()
        assertEquals(1, dismissed)
    }

    @Test
    fun aSuccessfulDetailCopyWritesToClipboardAndDismisses() {
        var written: String? = null
        val recording = fakeClipboard { entry ->
            written = entry?.clipData?.getItemAt(0)?.text?.toString()
        }
        var dismissed = 0
        compose.mainClock.autoAdvance = false
        compose.setContent {
            CompositionLocalProvider(LocalClipboard provides recording) {
                LemmaTheme {
                    val snackbar = remember { SnackbarHostState() }
                    FailureSnackbar(
                        notice = FailureNotice(UiText.Raw("Internal error"), detail = "trace-2"),
                        snackbar = snackbar,
                        onDismiss = { dismissed++ },
                    )
                    LemmaSnackbarHost(snackbar = snackbar, contentColor = LemmaTheme.colors.danger)
                }
            }
        }

        compose.mainClock.advanceTimeByFrame()
        compose.onNodeWithText("Copy details").performClick()
        compose.mainClock.advanceTimeByFrame()

        assertEquals("trace-2", written)
        compose.onNodeWithText("Copy failed").assertDoesNotExist()
        assertEquals(1, dismissed)
    }
}
