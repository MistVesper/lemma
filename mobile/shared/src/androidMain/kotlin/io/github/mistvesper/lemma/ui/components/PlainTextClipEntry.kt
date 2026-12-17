package io.github.mistvesper.lemma.ui.components

import android.content.ClipData
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.toClipEntry

internal fun plainTextClipEntry(text: String): ClipEntry =
    ClipData.newPlainText(null, text).toClipEntry()
