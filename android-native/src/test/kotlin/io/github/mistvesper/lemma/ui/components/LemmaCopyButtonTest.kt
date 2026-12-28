package io.github.mistvesper.lemma.ui.components

import android.content.ClipboardManager
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.Clipboard
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.coroutines.cancellation.CancellationException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.test.runTest
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.shadows.ShadowToast

@RunWith(RobolectricTestRunner::class)
class LemmaCopyButtonTest {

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
    fun aFailedCopyAnnouncesFailureShowsToastAndResetsAfterHold() {
        val failing = fakeClipboard { throw SecurityException("denied") }
        compose.setContent {
            CompositionLocalProvider(LocalClipboard provides failing) {
                LemmaTheme { LemmaCopyButton(text = "secret", label = "Copy") }
            }
        }

        compose.mainClock.autoAdvance = false
        compose.onNodeWithContentDescription("Copy").performClick()
        compose.mainClock.advanceTimeByFrame()

        compose.onNodeWithContentDescription("Copied").assertDoesNotExist()
        compose.onNodeWithContentDescription("Copy failed").assertIsDisplayed()
        assertEquals("Copy failed", ShadowToast.getTextOfLatestToast())

        compose.mainClock.advanceTimeBy(COPIED_MILLIS + 100L)
        compose.mainClock.advanceTimeByFrame()
        compose.onNodeWithContentDescription("Copy").assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy failed").assertDoesNotExist()
    }

    @Test
    fun aSuccessfulCopyAnnouncesCopiedAndResetsAfterHold() {
        var written: String? = null
        val recording = fakeClipboard { entry ->
            written = entry?.clipData?.getItemAt(0)?.text?.toString()
        }
        compose.setContent {
            CompositionLocalProvider(LocalClipboard provides recording) {
                LemmaTheme { LemmaCopyButton(text = "hello", label = "Copy") }
            }
        }

        compose.mainClock.autoAdvance = false
        compose.onNodeWithContentDescription("Copy").performClick()
        compose.mainClock.advanceTimeByFrame()

        assertEquals("hello", written)
        compose.onNodeWithContentDescription("Copied").assertIsDisplayed()
        compose.onNodeWithContentDescription("Copy failed").assertDoesNotExist()

        compose.mainClock.advanceTimeBy(COPIED_MILLIS + 100L)
        compose.mainClock.advanceTimeByFrame()
        compose.onNodeWithContentDescription("Copy").assertIsDisplayed()
    }

    @Test
    fun copyPlainTextReturnsFalseOnFailureAndPropagatesCancellation() = runTest {
        val failing = fakeClipboard { throw SecurityException("blocked") }
        val cancelling = fakeClipboard { throw CancellationException("cancelled") }
        val succeeding = fakeClipboard {}

        assertTrue(succeeding.copyPlainText("ok"))
        assertFalse(failing.copyPlainText("denied"))
        assertFailsWith<CancellationException> { cancelling.copyPlainText("stop") }
    }
}
