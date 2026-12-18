package io.github.mistvesper.lemma

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.mistvesper.lemma.client.EngineOpener
import io.github.mistvesper.lemma.client.LemmaApi
import io.github.mistvesper.lemma.i18n.UiText
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.errors_engine_failed

/** Opens the in-process engine once; [state] decides which part of the app shows. */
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

    override fun onCleared() {
        engineOpener.shutdown()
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
                } catch (_: Throwable) {
                    AppState.Failed(UiText.Resource(Res.string.errors_engine_failed))
                }
        }
    }
}
