package io.github.mistvesper.lemma.client

/** Opens a [LemmaApi] against the in-process loopback engine. */
interface EngineOpener {

    /**
     * Opens the in-process engine, migrating its database on first use; throws when the engine
     * cannot start, such as a [ServiceException] or a native library load failure.
     */
    suspend fun open(): LemmaApi

    /** Requests asynchronous shutdown of the running engine when the host exits. */
    fun shutdown()
}
