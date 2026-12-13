package io.github.mistvesper.lemma.client

/** A user message waiting in a running session's steer or follow-up queue. */
data class ClientQueuedInput(
    val messageId: String,
    val content: String,
    val providerId: String,
    val model: String,
    val delivery: ClientInputDelivery,
)
