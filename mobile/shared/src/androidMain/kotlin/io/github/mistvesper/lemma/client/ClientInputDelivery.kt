package io.github.mistvesper.lemma.client

/** How a user message is delivered to a session: starting idle, steering, or following up. */
enum class ClientInputDelivery {
    Start,
    Steer,
    FollowUp,
}
