package io.github.mistvesper.lemma.ui.components

import androidx.compose.runtime.Immutable

private const val MIN_FENCE_LENGTH = 3
private const val DEFAULT_LINE_CHUNK_SIZE = 40

/**
 * One top-level block produced by [splitMarkdownChunks], keyed by sequential [index] so streaming
 * updates only re-parse the trailing active block.
 */
@Immutable
sealed interface MarkdownChunk {
    val index: Int

    @Immutable data class Prose(override val index: Int, val raw: String) : MarkdownChunk

    @Immutable
    data class CodeFence(
        override val index: Int,
        val code: String,
        val language: String?,
        val closed: Boolean,
    ) : MarkdownChunk
}

/**
 * Splits [content] into top-level prose and fenced-code blocks at blank lines outside fences.
 * Unclosed trailing fences yield a [MarkdownChunk.CodeFence] with `closed = false` so streaming
 * avoids running full syntax highlighting on incomplete code.
 */
fun splitMarkdownChunks(content: String): List<MarkdownChunk> {
    if (content.isEmpty()) return emptyList()
    val chunks = mutableListOf<MarkdownChunk>()
    val prose = mutableListOf<String>()
    var fenceChar = '\u0000'
    var fenceLen = 0
    var fenceLang: String? = null
    val fenceLines = mutableListOf<String>()

    fun flushProse() {
        if (prose.isNotEmpty()) {
            chunks += MarkdownChunk.Prose(chunks.size, prose.joinToString("\n"))
            prose.clear()
        }
    }

    for (line in content.split('\n')) {
        if (fenceLen == 0) {
            val opening = parseFenceOpen(line)
            if (opening != null) {
                flushProse()
                fenceChar = opening.char
                fenceLen = opening.length
                fenceLang = opening.language
            } else if (line.isBlank()) {
                flushProse()
            } else {
                prose += line
            }
        } else if (isFenceClose(line, fenceChar, fenceLen)) {
            chunks +=
                MarkdownChunk.CodeFence(
                    index = chunks.size,
                    code = fenceLines.joinToString("\n"),
                    language = fenceLang,
                    closed = true,
                )
            fenceLines.clear()
            fenceLen = 0
            fenceLang = null
        } else {
            fenceLines += line
        }
    }

    if (fenceLen > 0) {
        chunks +=
            MarkdownChunk.CodeFence(
                index = chunks.size,
                code = fenceLines.joinToString("\n"),
                language = fenceLang,
                closed = false,
            )
    } else {
        flushProse()
    }
    return chunks
}

/**
 * Splits [text] into line chunks of at most [chunkSize] lines for virtualized `LazyColumn` views.
 */
fun splitLineChunks(text: String, chunkSize: Int = DEFAULT_LINE_CHUNK_SIZE): List<String> =
    text.split('\n').chunked(chunkSize) { it.joinToString("\n") }

private data class FenceOpen(val char: Char, val length: Int, val language: String?)

private fun parseFenceOpen(line: String): FenceOpen? {
    val trimmed = line.trimStart()
    val first = trimmed.firstOrNull() ?: return null
    if (first != '`' && first != '~') return null
    var count = 0
    while (count < trimmed.length && trimmed[count] == first) count++
    val info = trimmed.substring(count).trim()
    return if (count >= MIN_FENCE_LENGTH && (first != '`' || '`' !in info)) {
        FenceOpen(first, count, info.ifEmpty { null })
    } else {
        null
    }
}

private fun isFenceClose(line: String, fenceChar: Char, fenceLen: Int): Boolean {
    val trimmed = line.trim()
    return trimmed.length >= fenceLen && trimmed.all { it == fenceChar }
}
