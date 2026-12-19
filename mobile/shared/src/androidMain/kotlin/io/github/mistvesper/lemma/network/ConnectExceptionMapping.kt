package io.github.mistvesper.lemma.network

import com.connectrpc.Code
import com.connectrpc.ConnectException
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.Unavailable
import io.github.mistvesper.lemma.client.ServiceException
import java.io.IOException
import kotlinx.coroutines.CancellationException

/**
 * What a Connect error means to the caller: the [ServiceException] carrying the failure to show, or
 * a [CancellationException] when the call was cancelled.
 */
internal fun ConnectException.toThrowable(): Throwable =
    if (isCancellation()) CancellationException(message, this)
    else ServiceException(toFailure(), this)

private fun ConnectException.isCancellation(): Boolean =
    code == Code.CANCELED || exception is CancellationException

/**
 * The failure of this error: the `lemma.v1.Failure` the engine attached as a detail, or else the
 * client-only reason of a request the engine never answered.
 */
private fun ConnectException.toFailure(): Failure =
    unpackedDetails(Failure::class).firstOrNull()
        ?: when {
            code == Code.DEADLINE_EXCEEDED ->
                unavailableFailure(Unavailable.Reason.REASON_REQUEST_TIMEOUT, rawDetail())
            code == Code.UNAVAILABLE || exception is IOException ->
                unavailableFailure(Unavailable.Reason.REASON_ENGINE_DISCONNECTED, rawDetail())
            else -> internalFailure(rawDetail())
        }

private fun ConnectException.rawDetail(): String = exception?.message ?: message.orEmpty()
