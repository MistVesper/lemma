package io.github.mistvesper.lemma.engine

import io.github.mistvesper.lemma.uniffi.EngineException
import io.github.mistvesper.lemma.uniffi.LemmaEngine
import okhttp3.Interceptor

/**
 * The loopback HTTP engine over one data directory, authenticating OkHttp requests through
 * [bearerInterceptor] against [baseUrl].
 */
class Engine private constructor(private val engine: LemmaEngine) {
    private val endpoint = engine.endpoint()

    /** Loopback HTTP base URL (`http://127.0.0.1:<port>`) of this engine. */
    val baseUrl: String = "http://127.0.0.1:${endpoint.port}"

    /** Attaches the per-launch 256-bit Bearer credential to outgoing OkHttp requests. */
    val bearerInterceptor: Interceptor = Interceptor { chain ->
        chain.proceed(
            chain
                .request()
                .newBuilder()
                .header("Authorization", "Bearer ${endpoint.token}")
                .build()
        )
    }

    /** Non-blocking shutdown trigger aborting active turns and closing open streams. */
    fun abort() = engine.abort()

    /** Stops the loopback listener, closes the database, and releases `lemma.lock`. */
    suspend fun close() = engine.shutdown()

    companion object {
        /**
         * Opens the engine over [dataDir], migrating its database and binding `127.0.0.1:0`; throws
         * [EngineException] when the engine cannot start.
         */
        suspend fun open(dataDir: String): Engine = Engine(LemmaEngine.open(dataDir))
    }
}
