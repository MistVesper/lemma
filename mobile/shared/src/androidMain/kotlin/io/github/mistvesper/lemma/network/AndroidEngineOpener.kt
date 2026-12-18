package io.github.mistvesper.lemma.network

import android.util.Log
import io.github.mistvesper.lemma.client.EngineOpener
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import io.github.mistvesper.lemma.engine.Engine
import io.github.mistvesper.lemma.uniffi.EngineException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

internal const val ENGINE_CLOSE_LOG_TAG = "LemmaEngine"

/**
 * Opens clients of the loopback engine over [dataDir]; the engine starts once per opener, so the
 * app holds one opener for its process. Every [open] installs the platform verifier first, which
 * loads the native library.
 */
@Suppress("InjectDispatcher")
class AndroidEngineOpener(
    private val dataDir: String,
    private val installPlatformVerifier: () -> Unit,
    private val shutdownScope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.IO),
) : EngineOpener {
    private val mutex = Mutex()
    private var engine: Engine? = null

    override suspend fun open(): LemmaApi {
        installPlatformVerifier()
        val started = engine()
        return ConnectLemmaApi(LemmaRpcClient(started.baseUrl, started.bearerInterceptor))
    }

    override fun shutdown() {
        shutdownScope.launch { close() }
    }

    /** Stops the loopback listener, closes the database, and releases `lemma.lock`. */
    suspend fun close() = mutex.withLock {
        val started = engine
        engine = null
        if (started != null) closeQuietly { started.close() }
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

/** Runs [close], logging the failure it throws instead of propagating it. */
@Suppress("TooGenericExceptionCaught")
internal suspend fun closeQuietly(close: suspend () -> Unit) {
    try {
        close()
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        Log.e(ENGINE_CLOSE_LOG_TAG, "Closing the engine failed", e)
    }
}
