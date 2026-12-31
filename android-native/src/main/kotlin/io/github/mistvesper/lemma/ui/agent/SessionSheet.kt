package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.saveable.Saver
import io.github.mistvesper.lemma.surface.TurnView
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

    data object Usage : SessionSheet

    data object Directories : SessionSheet

    data object RequestParams : SessionSheet

    data class Step(val stepId: String) : SessionSheet

    data class Code(val messageId: String, val blockIndex: Int) : SessionSheet
}

/** A code block's text and language, looked up by reply ID on the active path. */
internal data class ResolvedCodeBlock(val code: String, val language: String?)

internal val SessionSheetSaver: Saver<SessionSheet, String> =
    Saver(save = { encodeSessionSheet(it) }, restore = ::decodeSessionSheet)

internal fun encodeSessionSheet(sheet: SessionSheet): String =
    when (sheet) {
        SessionSheet.None -> ""
        SessionSheet.ModelPicker -> "model"
        SessionSheet.Tree -> "tree"
        SessionSheet.Usage -> "usage"
        SessionSheet.Directories -> "directories"
        SessionSheet.RequestParams -> "params"
        is SessionSheet.Step -> "step:${sheet.stepId}"
        is SessionSheet.Code -> "code:${sheet.blockIndex}:${sheet.messageId}"
    }

internal fun decodeSessionSheet(raw: String): SessionSheet =
    when {
        raw == "model" -> SessionSheet.ModelPicker
        raw == "tree" -> SessionSheet.Tree
        raw == "usage" -> SessionSheet.Usage
        raw == "directories" -> SessionSheet.Directories
        raw == "params" -> SessionSheet.RequestParams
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

/** Resolves code chunk [blockIndex] of the reply [messageId], or null when unavailable. */
internal fun findCodeBlock(
    turns: List<TurnView>,
    messageId: String,
    blockIndex: Int,
): ResolvedCodeBlock? {
    val reply = turns.firstNotNullOfOrNull { turn ->
        turn.reply?.takeIf { it.messageId == messageId }
    }
    val chunks = splitMarkdownChunks(reply?.text ?: return null)
    val chunk = chunks.getOrNull(blockIndex) as? MarkdownChunk.CodeFence
    return chunk?.let { ResolvedCodeBlock(it.code, it.language) }
}
