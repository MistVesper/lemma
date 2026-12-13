package io.github.mistvesper.lemma.client

/** The committed or queued [messageId] of a sent input and its [disposition]. */
data class ClientSendInputResult(
    val messageId: String,
    val disposition: ClientInputDisposition,
)
