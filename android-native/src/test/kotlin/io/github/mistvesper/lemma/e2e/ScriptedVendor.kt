package io.github.mistvesper.lemma.e2e

import java.net.InetAddress
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import mockwebserver3.Dispatcher
import mockwebserver3.MockResponse
import mockwebserver3.MockResponseBody
import mockwebserver3.MockWebServer
import mockwebserver3.RecordedRequest
import mockwebserver3.SocketEffect
import okio.BufferedSink
import org.json.JSONArray
import org.json.JSONObject

/**
 * Loopback OpenAI Chat Completions server that streams the script of [scripts] whose prompt the
 * last user message contains; [close] releases every gate first.
 */
class ScriptedVendor(private val scripts: List<ReplyScript>) : AutoCloseable {
    private val server = MockWebServer()
    private val gates = scripts.flatMap { it.gates }.associateWith { Gate() }
    private val chatRequests = CopyOnWriteArrayList<JSONObject>()

    /** The body of every chat request, oldest first. */
    val requests: List<JSONObject>
        get() = chatRequests

    val baseUrl: String
        get() = "http://127.0.0.1:${server.port}/v1"

    fun start() {
        server.dispatcher =
            object : Dispatcher() {
                override fun dispatch(request: RecordedRequest): MockResponse = answer(request)
            }
        server.start(InetAddress.getByName("127.0.0.1"), 0)
    }

    /** Whether a reply has sent everything before the gate [name]. */
    fun hasReached(name: String): Boolean = gates.getValue(name).reached.count == 0L

    /** Lets the reply waiting at the gate [name], now or later, continue. */
    fun release(name: String) = gates.getValue(name).released.countDown()

    override fun close() {
        gates.keys.forEach(::release)
        server.close()
    }

    private fun answer(request: RecordedRequest): MockResponse {
        if (request.url.encodedPath != "/v1/chat/completions") return MockResponse(code = 404)
        val chat = JSONObject(request.body?.utf8().orEmpty())
        chatRequests += chat
        val prompt = chat.lastUserContent()
        val script = scripts.find { it.prompt in prompt } ?: return MockResponse(code = 400)
        return MockResponse.Builder()
            .body(StreamedReply(script))
            .removeHeader("Content-Length")
            .setHeader("Content-Type", "text/event-stream")
            .setHeader("Connection", "close")
            .onResponseEnd(SocketEffect.ShutdownConnection)
            .build()
    }

    private class Gate {
        val reached = CountDownLatch(1)
        val released = CountDownLatch(1)
    }

    /** The events of [script], ended by the end of the connection. */
    private inner class StreamedReply(private val script: ReplyScript) : MockResponseBody {
        override val contentLength = -1L

        override fun writeTo(sink: BufferedSink) {
            for (chunk in script.chunks) {
                when (chunk) {
                    is ReplyChunk.Text -> sink.send(delta(chunk.content))
                    is ReplyChunk.Gate -> {
                        val gate = gates.getValue(chunk.name)
                        gate.reached.countDown()
                        gate.released.await()
                    }
                }
            }
            sink.send("""{"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}""")
            sink.send(usage(script))
            sink.send("[DONE]")
        }
    }
}

/** The text of the last user message of this chat request. */
fun JSONObject.lastUserContent(): String {
    val messages = getJSONArray("messages")
    return List(messages.length(), messages::getJSONObject)
        .last { it.getString("role") == "user" }
        .get("content")
        .toString()
}

private fun BufferedSink.send(data: String) {
    writeUtf8("data: $data\n\n")
    flush()
}

private fun delta(content: String): String {
    val choice = JSONObject().put("index", 0).put("delta", JSONObject().put("content", content))
    return JSONObject().put("choices", JSONArray().put(choice)).toString()
}

private fun usage(script: ReplyScript): String {
    val usage =
        JSONObject()
            .put("prompt_tokens", script.inputTokens)
            .put("completion_tokens", script.outputTokens)
            .put("total_tokens", script.inputTokens + script.outputTokens)
    return JSONObject().put("choices", JSONArray()).put("usage", usage).toString()
}
