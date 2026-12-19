package io.github.mistvesper.lemma.network

import io.github.mistvesper.gen.lemma.v1.Internal
import io.github.mistvesper.lemma.client.ServiceException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Rule
import org.junit.rules.TemporaryFolder

@OptIn(ExperimentalCoroutinesApi::class)
class AndroidEngineOpenerTest {

    @get:Rule val dataDir = TemporaryFolder()

    @Test
    fun theEngineOpensOnceForEveryClientAndShutsDownCleanly() = runTest {
        var installs = 0
        val engineOpener =
            AndroidEngineOpener(
                dataDir.newFolder().path,
                installPlatformVerifier = { installs++ },
                shutdownScope = this,
            )

        val first = engineOpener.open()
        val second = engineOpener.open()

        assertEquals(2, installs)
        assertEquals(emptyList(), first.listSessions())
        assertEquals(emptyList(), second.listSessions())
        engineOpener.shutdown()
        advanceUntilIdle()
        engineOpener.close()
    }

    @Test
    fun anEngineThatCannotOpenFailsWithAnInternalFailure() = runTest {
        val engineOpener =
            AndroidEngineOpener(
                dataDir.newFile().path,
                installPlatformVerifier = {},
                shutdownScope = this,
            )

        val failure = assertFailsWith<ServiceException> { engineOpener.open() }

        assertEquals(Internal.Reason.REASON_GENERAL, failure.failure.internal.reason)
        assertTrue(failure.failure.detail.isNotEmpty())
    }

    @Test
    fun aPlatformVerifierThatCannotLoadStopsTheEngineFromOpening() = runTest {
        val engineOpener =
            AndroidEngineOpener(
                dataDir.newFolder().path,
                installPlatformVerifier = { throw UnsatisfiedLinkError("lemma_uniffi") },
                shutdownScope = this,
            )

        assertFailsWith<UnsatisfiedLinkError> { engineOpener.open() }
    }
}
