package io.github.mistvesper.lemma.network

import android.util.Log
import io.github.mistvesper.lemma.client.EngineOpener
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.uniffi.EngineException
import io.github.mistvesper.lemma.uniffi.LemmaEngine
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

internal const val ENGINE_CLOSE_LOG_TAG = "LemmaEngine"

/**
 * Opens clients of the in-process engine over [dataDir]; the engine starts once per opener, so the
 * app holds one opener for its process. Every [open] installs the platform verifier first, which
 * loads the native library.
 */
class AndroidEngineOpener(
    private val dataDir: String,
    private val installPlatformVerifier: () -> Unit,
) : EngineOpener {
    private val mutex = Mutex()
    private var engine: LemmaEngine? = null

    override suspend fun open(): LemmaApi {
        installPlatformVerifier()
        return UniffiLemmaApi(engine())
    }

    /** Stops the engine and releases `lemma.lock`; the next [open] starts a new engine. */
    suspend fun close() = mutex.withLock {
        val started = engine
        engine = null
        if (started != null) closeQuietly { started.shutdown() }
    }

    private suspend fun engine(): LemmaEngine = mutex.withLock {
        engine
            ?: try {
                    LemmaEngine.open(dataDir)
                } catch (e: EngineException) {
                    throw e.toServiceException()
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
