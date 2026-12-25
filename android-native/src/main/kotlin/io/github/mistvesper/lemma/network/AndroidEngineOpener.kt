package io.github.mistvesper.lemma.network

import android.util.Log
import io.github.mistvesper.lemma.client.EngineOpener
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.uniffi.EngineException
import io.github.mistvesper.lemma.uniffi.LemmaEngine
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

internal const val ENGINE_CLOSE_LOG_TAG = "LemmaEngine"

/**
 * Opens clients of the in-process engine over [dataDir]; the engine starts once per opener, so the
 * app holds one opener for its process. Every [open] installs the platform verifier first, which
 * loads the native library, and waits for a shutdown still in flight, so that reopening starts
 * after `lemma.lock` is released.
 */
@Suppress("InjectDispatcher")
class AndroidEngineOpener(
    private val dataDir: String,
    private val installPlatformVerifier: () -> Unit,
    private val shutdownScope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.IO),
) : EngineOpener {
    private val mutex = Mutex()
    private var engine: LemmaEngine? = null
    @Volatile private var shutdownJob: Job? = null

    override suspend fun open(): LemmaApi {
        installPlatformVerifier()
        return UniffiLemmaApi(engine())
    }

    override fun shutdown() {
        shutdownJob = shutdownScope.launch { close() }
    }

    /** Stops the engine and releases `lemma.lock`. */
    suspend fun close() = mutex.withLock {
        val started = engine
        engine = null
        if (started != null) closeQuietly { started.shutdown() }
    }

    private suspend fun engine(): LemmaEngine {
        shutdownJob?.join()
        return mutex.withLock {
            engine
                ?: try {
                        LemmaEngine.open(dataDir)
                    } catch (e: EngineException) {
                        throw e.toServiceException()
                    }
                    .also { engine = it }
        }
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
