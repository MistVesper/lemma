package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.saveable.Saver
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.lemma.ui.components.MarkdownChunk
import io.github.mistvesper.lemma.ui.components.splitMarkdownChunks

/**
 * Mutually exclusive bottom-sheet state for [SessionStage]; persisted through [SessionSheetSaver]
 * storing only lightweight identifiers rather than raw code text.
 */
internal sealed interface SessionSheet {
    data object None : SessionSheet

    data object ModelPicker : SessionSheet

    data object Tree : SessionSheet

    data class Step(val stepId: String) : SessionSheet

    data class Code(val messageId: String, val blockIndex: Int) : SessionSheet
}

/** A code block's text and language, looked up by message ID in the active path. */
internal data class ResolvedCodeBlock(val code: String, val language: String?)

internal val SessionSheetSaver: Saver<SessionSheet, String> =
    Saver(save = { encodeSessionSheet(it) }, restore = ::decodeSessionSheet)

internal fun encodeSessionSheet(sheet: SessionSheet): String =
    when (sheet) {
        SessionSheet.None -> ""
        SessionSheet.ModelPicker -> "model"
        SessionSheet.Tree -> "tree"
        is SessionSheet.Step -> "step:${sheet.stepId}"
        is SessionSheet.Code -> "code:${sheet.blockIndex}:${sheet.messageId}"
    }

internal fun decodeSessionSheet(raw: String): SessionSheet =
    when {
        raw == "model" -> SessionSheet.ModelPicker
        raw == "tree" -> SessionSheet.Tree
        raw.startsWith("step:") -> SessionSheet.Step(raw.removePrefix("step:"))
        raw.startsWith("code:") -> {
            val payload = raw.removePrefix("code:")
            val blockIndex = payload.substringBefore(':').toIntOrNull()
            val messageId = payload.substringAfter(':', "")
            if (blockIndex != null && messageId.isNotEmpty()) {
                SessionSheet.Code(messageId, blockIndex)
            } else {
                SessionSheet.None
            }
        }
        else -> SessionSheet.None
    }

/** Resolves code chunk [blockIndex] inside message [messageId], or null when unavailable. */
internal fun findCodeBlock(
    messages: List<Message>,
    messageId: String,
    blockIndex: Int,
): ResolvedCodeBlock? {
    val message = messages.firstOrNull { it.id == messageId } ?: return null
    val chunk =
        splitMarkdownChunks(message.content).getOrNull(blockIndex) as? MarkdownChunk.CodeFence
    return chunk?.let { ResolvedCodeBlock(it.code, it.language) }
}
