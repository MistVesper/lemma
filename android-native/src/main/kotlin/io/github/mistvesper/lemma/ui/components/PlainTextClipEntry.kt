package io.github.mistvesper.lemma.ui.components

import android.content.ClipData
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.Clipboard
import androidx.compose.ui.platform.toClipEntry
import kotlin.coroutines.cancellation.CancellationException

internal fun plainTextClipEntry(text: String): ClipEntry =
    ClipData.newPlainText(null, text).toClipEntry()

/**
 * Writes [text] to this [Clipboard] and returns whether the write succeeded; cancellation is
 * rethrown while clipboard failures return false.
 */
internal suspend fun Clipboard.copyPlainText(text: String): Boolean = runCatching {
    setClipEntry(plainTextClipEntry(text))
}
    .onFailure { if (it is CancellationException) throw it }
    .isSuccess
