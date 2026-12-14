package io.github.mistvesper.lemma.client

/** An [EngineOpener] that counts open and shutdown calls and answers with [onOpen]. */
class FakeEngineOpener(api: LemmaApi) : EngineOpener {

    var openCalls = 0
        private set

    var shutdownCalls = 0
        private set

    var onOpen: suspend () -> LemmaApi = { api }

    override suspend fun open(): LemmaApi {
        openCalls++
        return onOpen()
    }

    override fun shutdown() {
        shutdownCalls++
    }
}
