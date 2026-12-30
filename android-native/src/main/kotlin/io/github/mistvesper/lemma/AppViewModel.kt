package io.github.mistvesper.lemma

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.EngineOpener
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.client.ServiceException
import io.github.mistvesper.lemma.client.detail
import io.github.mistvesper.lemma.i18n.FailureNotice
import io.github.mistvesper.lemma.i18n.UiText
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/**
 * Opens the in-process engine once; [state] decides which part of the app shows. The engine
 * outlives this view model, since [engineOpener] owns it for the whole process.
 */
class AppViewModel(private val engineOpener: EngineOpener) : ViewModel() {

    var state by mutableStateOf<AppState>(AppState.Opening)
        private set

    init {
        open()
    }

    /** Returns the ready [LemmaApi], or null while opening or failed. */
    fun readyApi(): LemmaApi? =
        when (val current = state) {
            is AppState.Ready -> current.api
            AppState.Opening,
            is AppState.Failed -> null
        }

    /** Reopens the engine after [AppState.Failed]; does nothing in other states. */
    fun retry() {
        if (state !is AppState.Failed) return
        open()
    }

    @Suppress("TooGenericExceptionCaught")
    private fun open() {
        state = AppState.Opening
        viewModelScope.launch {
            state =
                try {
                    AppState.Ready(engineOpener.open())
                } catch (e: CancellationException) {
                    throw e
                } catch (e: ServiceException) {
                    AppState.Failed(
                        FailureNotice(
                            UiText.Resource(R.string.common_engine_start_failed),
                            e.failure.detail,
                        )
                    )
                } catch (e: Throwable) {
                    AppState.Failed(
                        FailureNotice(
                            UiText.Resource(R.string.common_engine_start_failed),
                            e.message ?: e::class.simpleName.orEmpty(),
                        )
                    )
                }
        }
    }
}
