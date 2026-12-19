package io.github.mistvesper.lemma.network

import com.connectrpc.Code
import com.connectrpc.ConnectErrorDetail
import com.connectrpc.ConnectException
import com.connectrpc.extensions.GoogleJavaLiteProtobufStrategy
import io.github.mistvesper.gen.lemma.v1.Failure
import io.github.mistvesper.gen.lemma.v1.NotFound
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.engineDisconnectedFailure
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.client.notFoundFailure
import io.github.mistvesper.lemma.client.requestTimeoutFailure
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlinx.coroutines.CancellationException
import okio.ByteString.Companion.toByteString

class ConnectExceptionMappingTest {

    @Test
    fun aFailureDetailIsTheFailureOfTheCall() {
        val attached = notFoundFailure(NotFound.Resource.RESOURCE_SESSION, "gone")

        val thrown =
            ConnectException(Code.NOT_FOUND, "no session").withFailureDetail(attached).toThrowable()

        assertEquals(attached, assertIs<ServiceException>(thrown).failure)
    }

    @Test
    fun anUnavailableErrorWithoutADetailIsTheEngineBeingDisconnected() {
        val thrown = ConnectException(Code.UNAVAILABLE, "connection refused").toThrowable()

        assertEquals(engineDisconnectedFailure(), assertIs<ServiceException>(thrown).failure)
    }

    @Test
    fun anIoFailureIsTheEngineBeingDisconnected() {
        val thrown = ConnectException(Code.UNKNOWN, "unknown", IOException("offline")).toThrowable()

        assertEquals(engineDisconnectedFailure(), assertIs<ServiceException>(thrown).failure)
    }

    @Test
    fun aDeadlineExceededErrorIsARequestTimeout() {
        val thrown = ConnectException(Code.DEADLINE_EXCEEDED, "too slow").toThrowable()

        assertEquals(requestTimeoutFailure(), assertIs<ServiceException>(thrown).failure)
    }

    @Test
    fun aDeadlineExceededErrorThatCarriesAnIoCauseIsStillARequestTimeout() {
        val thrown =
            ConnectException(Code.DEADLINE_EXCEEDED, "timeout", IOException("timeout"))
                .toThrowable()

        assertEquals(requestTimeoutFailure(), assertIs<ServiceException>(thrown).failure)
    }

    @Test
    fun everyOtherErrorIsAnInternalFailureWithItsRawMessage() {
        val codes = listOf(Code.UNKNOWN, Code.INTERNAL_ERROR, Code.INVALID_ARGUMENT, Code.NOT_FOUND)

        assertEquals(
            codes.map { generalFailure("failed") },
            codes.map { code ->
                assertIs<ServiceException>(ConnectException(code, "failed").toThrowable()).failure
            },
        )
    }

    @Test
    fun anInternalFailureTakesItsDetailFromTheCauseThenFromTheConnectMessage() {
        val fromCause =
            ConnectException(Code.UNKNOWN, "unknown", IllegalStateException("boom")).toThrowable()
        val fromMessage =
            ConnectException(Code.UNKNOWN, "unknown", IllegalStateException()).toThrowable()
        val fromNothing = ConnectException(Code.INTERNAL_ERROR).toThrowable()

        assertEquals(generalFailure("boom"), assertIs<ServiceException>(fromCause).failure)
        assertEquals(generalFailure("unknown"), assertIs<ServiceException>(fromMessage).failure)
        assertEquals(generalFailure(""), assertIs<ServiceException>(fromNothing).failure)
    }

    @Test
    fun aCancelledCallCarriesNoFailure() {
        val canceled = ConnectException(Code.CANCELED, "stream canceled")
        val aborted = ConnectException(Code.UNKNOWN, "aborted", CancellationException("aborted"))

        assertIs<CancellationException>(canceled.toThrowable())
        assertIs<CancellationException>(aborted.toThrowable())
    }
}

private fun ConnectException.withFailureDetail(failure: Failure): ConnectException =
    withErrorDetails(
        GoogleJavaLiteProtobufStrategy().errorDetailParser(),
        listOf(ConnectErrorDetail("lemma.v1.Failure", failure.toByteArray().toByteString())),
    )
