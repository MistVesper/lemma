package io.github.mistvesper.lemma.e2e

import java.io.File
import org.json.JSONObject

/** One step of a scripted reply. */
sealed interface ReplyChunk {
    /** Streams [content]. */
    data class Text(val content: String) : ReplyChunk

    /** Waits until the test releases the gate [name]. */
    data class Gate(val name: String) : ReplyChunk
}

/** One scripted turn of the vendor, from the files the web and desktop journeys share. */
data class ReplyScript(
    val prompt: String,
    val chunks: List<ReplyChunk>,
    val inputTokens: Int,
    val outputTokens: Int,
) {
    val gates: List<String> = chunks.filterIsInstance<ReplyChunk.Gate>().map { it.name }

    val fullText: String = textOf(chunks)

    val textBeforeGate: String = textOf(chunks.takeWhile { it is ReplyChunk.Text })

    val textAfterGate: String = fullText.removePrefix(textBeforeGate)
}

/** Reads the script [name] of `e2e/replies/`. */
fun replyScript(name: String): ReplyScript {
    val directory = checkNotNull(System.getProperty("lemma.e2e.repliesDir"))
    val script = JSONObject(File(directory, "$name.json").readText())
    val chunks = script.getJSONArray("chunks")
    val usage = script.getJSONObject("usage")
    return ReplyScript(
        prompt = script.getString("prompt"),
        chunks = List(chunks.length()) { index -> chunkOf(chunks.getJSONObject(index)) },
        inputTokens = usage.getInt("inputTokens"),
        outputTokens = usage.getInt("outputTokens"),
    )
}

private fun chunkOf(chunk: JSONObject): ReplyChunk =
    if (chunk.has("gate")) ReplyChunk.Gate(chunk.getString("gate"))
    else ReplyChunk.Text(chunk.getString("text"))

private fun textOf(chunks: List<ReplyChunk>): String =
    chunks.filterIsInstance<ReplyChunk.Text>().joinToString("") { it.content }
