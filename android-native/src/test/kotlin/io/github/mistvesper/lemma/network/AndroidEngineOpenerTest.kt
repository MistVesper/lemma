package io.github.mistvesper.lemma.network

import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.detail
import io.github.mistvesper.lemma.core.FailureReason
import io.github.mistvesper.lemma.surface.ClientFailure
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs
import kotlin.test.assertTrue
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import org.junit.Rule
import org.junit.rules.TemporaryFolder

class AndroidEngineOpenerTest {

    @get:Rule val dataDir = TemporaryFolder()

    @Test
    fun theEngineOpensOnceForEveryClient() = runTest {
        var installs = 0
        val engineOpener =
            AndroidEngineOpener(
                dataDir.newFolder().path,
                installPlatformVerifier = { installs++ },
            )

        val first = engineOpener.open()
        val second = engineOpener.open()

        assertEquals(2, installs)
        assertEquals(emptyList(), first.watchSessions().first().sessions)
        assertEquals(emptyList(), second.watchSessions().first().sessions)
        engineOpener.close()
    }

    @Test
    fun anEngineThatCannotOpenFailsWithAnInternalFailure() = runTest {
        val engineOpener = AndroidEngineOpener(dataDir.newFile().path, installPlatformVerifier = {})

        val failure = assertFailsWith<ServiceException> { engineOpener.open() }

        val answered = assertIs<ClientFailure.Answered>(failure.failure).v1
        assertEquals(FailureReason.Internal, answered.reason)
        assertTrue(failure.failure.detail.isNotEmpty())
    }

    @Test
    fun aPlatformVerifierThatCannotLoadStopsTheEngineFromOpening() = runTest {
        val engineOpener =
            AndroidEngineOpener(
                dataDir.newFolder().path,
                installPlatformVerifier = { throw UnsatisfiedLinkError("lemma_uniffi") },
            )

        assertFailsWith<UnsatisfiedLinkError> { engineOpener.open() }
    }

    @Test
    fun openingAfterCloseStartsANewEngineOverTheSameDataDirectory() = runTest {
        val engineOpener =
            AndroidEngineOpener(dataDir.newFolder().path, installPlatformVerifier = {})

        val before = engineOpener.open()
        engineOpener.close()
        val after = engineOpener.open()

        assertEquals(emptyList(), after.watchSessions().first().sessions)
        val stale = assertFailsWith<ServiceException> { before.watchSessions().first() }
        assertEquals(ClientFailure.EngineDisconnected, stale.failure)
        engineOpener.close()
    }
}
