package io.github.mistvesper.lemma.network

import io.github.mistvesper.lemma.client.EngineOpener
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import io.github.mistvesper.lemma.engine.Engine
import io.github.mistvesper.lemma.uniffi.EngineException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * Opens clients of the loopback engine over [dataDir]; the engine starts once per opener, so the
 * app holds one opener for its process.
 */
@Suppress("InjectDispatcher")
class AndroidEngineOpener(
    private val dataDir: String,
    private val shutdownScope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.IO),
) : EngineOpener {
    private val mutex = Mutex()
    private var engine: Engine? = null

    override suspend fun open(): LemmaApi {
        val started = engine()
        return ConnectLemmaApi(LemmaRpcClient(started.baseUrl, started.bearerInterceptor))
    }

    override fun shutdown() {
        shutdownScope.launch { close() }
    }

    /** Stops the loopback listener, closes the database, and releases `lemma.lock`. */
    suspend fun close() = mutex.withLock {
        engine?.close()
        engine = null
    }

    private suspend fun engine(): Engine = mutex.withLock {
        engine
            ?: try {
                    Engine.open(dataDir)
                } catch (e: EngineException) {
                    throw ServiceException(ServiceFailure.Unspecified, e)
                }
                .also { engine = it }
    }
}
