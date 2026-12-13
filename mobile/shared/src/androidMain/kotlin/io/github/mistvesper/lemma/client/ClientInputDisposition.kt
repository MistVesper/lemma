package io.github.mistvesper.lemma.client

/** How the service accepted a sent user message: started immediately or queued on an active run. */
enum class ClientInputDisposition {
    Started,
    QueuedSteer,
    QueuedFollowUp,
}
