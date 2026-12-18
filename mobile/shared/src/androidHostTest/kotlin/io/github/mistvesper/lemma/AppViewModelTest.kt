package io.github.mistvesper.lemma

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import io.github.mistvesper.lemma.client.FakeEngineOpener
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.ServiceFailure
import io.github.mistvesper.lemma.i18n.UiText
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.errors_engine_failed

@OptIn(ExperimentalCoroutinesApi::class)
class AppViewModelTest {

    private val api = FakeLemmaApi()
    private val engineOpener = FakeEngineOpener(api)
    private val dispatcher = StandardTestDispatcher()

    @BeforeTest
    fun setUp() {
        Dispatchers.setMain(dispatcher)
    }

    @AfterTest
    fun tearDown() {
        Dispatchers.resetMain()
    }

    @Test
    fun opensTheEngineOnStartIgnoresRetryUnlessFailedAndShutsDownOnClear() = runTest {
        val opening = CompletableDeferred<Unit>()
        engineOpener.onOpen = {
            opening.await()
            api
        }
        val store = ViewModelStore()
        val factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T =
                    AppViewModel(engineOpener) as T
            }
        val viewModel = ViewModelProvider.create(store, factory)[AppViewModel::class]
        runCurrent()

        assertEquals(AppState.Opening, viewModel.state)
        assertNull(viewModel.readyApi())
        viewModel.retry()
        assertEquals(1, engineOpener.openCalls)

        opening.complete(Unit)
        advanceUntilIdle()
        assertEquals(AppState.Ready(api), viewModel.state)
        assertSame(api, viewModel.readyApi())
        viewModel.retry()
        assertEquals(1, engineOpener.openCalls)

        store.clear()
        assertEquals(1, engineOpener.shutdownCalls)
    }

    @Test
    fun aFailedEngineStartCanBeRetried() = runTest {
        var fail = true
        engineOpener.onOpen = {
            if (fail) throw ServiceException(ServiceFailure.Unspecified)
            api
        }
        val viewModel = AppViewModel(engineOpener)
        advanceUntilIdle()

        assertEquals(
            AppState.Failed(UiText.Resource(Res.string.errors_engine_failed)),
            viewModel.state,
        )
        assertNull(viewModel.readyApi())
        fail = false
        viewModel.retry()
        assertEquals(AppState.Opening, viewModel.state)
        advanceUntilIdle()

        assertEquals(AppState.Ready(api), viewModel.state)
        assertEquals(2, engineOpener.openCalls)
    }

    @Test
    fun anEngineStartThatFailsOutsideServiceFailuresShowsTheFailureScreen() = runTest {
        engineOpener.onOpen = { throw UnsatisfiedLinkError("lemma_uniffi") }
        val viewModel = AppViewModel(engineOpener)
        advanceUntilIdle()

        assertEquals(
            AppState.Failed(UiText.Resource(Res.string.errors_engine_failed)),
            viewModel.state,
        )
        assertNull(viewModel.readyApi())
    }

    @Test
    fun anEngineStartCancelledWithTheViewModelStaysOpening() = runTest {
        engineOpener.onOpen = { awaitCancellation() }
        val store = ViewModelStore()
        val factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T =
                    AppViewModel(engineOpener) as T
            }
        val viewModel = ViewModelProvider.create(store, factory)[AppViewModel::class]
        runCurrent()

        store.clear()
        advanceUntilIdle()

        assertEquals(AppState.Opening, viewModel.state)
        assertEquals(1, engineOpener.shutdownCalls)
    }
}
