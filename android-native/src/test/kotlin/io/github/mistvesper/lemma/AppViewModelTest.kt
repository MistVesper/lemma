package io.github.mistvesper.lemma

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import io.github.mistvesper.lemma.client.FakeEngineOpener
import io.github.mistvesper.lemma.client.FakeLemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.generalFailure
import io.github.mistvesper.lemma.i18n.FailureNotice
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

    /** The view model of an activity that keeps its view models in [store]. */
    private fun viewModelIn(store: ViewModelStore): AppViewModel {
        val factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T =
                    AppViewModel(engineOpener) as T
            }
        return ViewModelProvider.create(store, factory)[AppViewModel::class]
    }

    @Test
    fun opensTheEngineOnStartIgnoresRetryUnlessFailedAndOpensAgainForANewActivity() = runTest {
        val opening = CompletableDeferred<Unit>()
        engineOpener.onOpen = {
            opening.await()
            api
        }
        val store = ViewModelStore()
        val viewModel = viewModelIn(store)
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
        assertEquals(1, engineOpener.openCalls)

        val recreated = viewModelIn(ViewModelStore())
        advanceUntilIdle()
        assertEquals(AppState.Ready(api), recreated.state)
        assertEquals(2, engineOpener.openCalls)
    }

    @Test
    fun aFailedEngineStartCanBeRetried() = runTest {
        var fail = true
        engineOpener.onOpen = {
            if (fail) throw ServiceException(generalFailure("db: locked"))
            api
        }
        val viewModel = AppViewModel(engineOpener)
        advanceUntilIdle()

        assertEquals(
            AppState.Failed(
                FailureNotice(UiText.Resource(R.string.common_engine_start_failed), "db: locked")
            ),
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
    fun anEngineStartThatFailsOutsideServiceCallsShowsTheFailureScreen() = runTest {
        engineOpener.onOpen = { throw UnsatisfiedLinkError("lemma_uniffi") }
        val viewModel = AppViewModel(engineOpener)
        advanceUntilIdle()

        assertEquals(
            AppState.Failed(
                FailureNotice(
                    UiText.Resource(R.string.common_engine_start_failed),
                    "lemma_uniffi",
                )
            ),
            viewModel.state,
        )
        assertNull(viewModel.readyApi())
    }

    @Test
    fun anEngineStartFailureWithoutMessageFallsBackToTheExceptionTypeName() = runTest {
        engineOpener.onOpen = { throw IllegalStateException() }
        val viewModel = AppViewModel(engineOpener)
        advanceUntilIdle()

        assertEquals(
            AppState.Failed(
                FailureNotice(
                    UiText.Resource(R.string.common_engine_start_failed),
                    "IllegalStateException",
                )
            ),
            viewModel.state,
        )
    }

    @Test
    fun anEngineStartCancelledWithTheViewModelStaysOpening() = runTest {
        engineOpener.onOpen = { awaitCancellation() }
        val store = ViewModelStore()
        val viewModel = viewModelIn(store)
        runCurrent()

        store.clear()
        advanceUntilIdle()

        assertEquals(AppState.Opening, viewModel.state)
    }
}
