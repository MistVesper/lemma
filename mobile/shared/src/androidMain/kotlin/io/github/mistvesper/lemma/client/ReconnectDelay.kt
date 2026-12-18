package io.github.mistvesper.lemma.client

private const val MAX_RECONNECT_DELAY_MILLIS = 10_000L

/**
 * The wait before a stream reconnects after [failures] consecutive failures, counted from one:
 * [baseMillis] for the first failure, doubling per failure, capped at ten seconds.
 */
fun reconnectDelayMillis(baseMillis: Long, failures: Int): Long {
    var wait = baseMillis
    repeat(failures - 1) {
        if (wait >= MAX_RECONNECT_DELAY_MILLIS) return MAX_RECONNECT_DELAY_MILLIS
        wait *= 2
    }
    return wait.coerceAtMost(MAX_RECONNECT_DELAY_MILLIS)
}
