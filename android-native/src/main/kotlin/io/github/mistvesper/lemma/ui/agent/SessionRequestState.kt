package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.ParamControl
import io.github.mistvesper.lemma.core.ParamControlVariant
import io.github.mistvesper.lemma.core.ParamState
import io.github.mistvesper.lemma.core.ParamSurface
import io.github.mistvesper.lemma.core.SessionSettings
import io.github.mistvesper.lemma.core.WebSearchMode
import io.github.mistvesper.lemma.surface.ModelChoice
import kotlinx.coroutines.sync.Mutex

/** Empty per-session request settings with no chosen web search mode or parameter states. */
internal val EMPTY_SESSION_SETTINGS = SessionSettings(webSearchMode = null, params = emptyMap())

/** Key of one model's parameter map inside [SessionSettings.params]. */
internal fun requestModelKey(choice: ModelChoice): String = "${choice.endpointId}/${choice.model}"

/** Whether [settings] carries neither a chosen web search mode nor any non-empty model params. */
internal fun isEmptySessionSettings(settings: SessionSettings): Boolean =
    settings.webSearchMode == null && settings.params.values.all { it.isEmpty() }

/**
 * Normalized structural equality of [left] and [right], ignoring empty per-model parameter maps.
 */
internal fun sessionSettingsEqual(left: SessionSettings, right: SessionSettings): Boolean =
    left.webSearchMode == right.webSearchMode &&
        normalizedParams(left.params) == normalizedParams(right.params)

/** Returns [settings] with one parameter [name] set to [state] under [modelKey]. */
internal fun withModelParamState(
    settings: SessionSettings,
    modelKey: String,
    name: String,
    state: ParamState,
): SessionSettings {
    val updatedModel = settings.params[modelKey].orEmpty() + (name to state)
    return settings.copy(params = settings.params + (modelKey to updatedModel))
}

/** Returns [settings] with [webSearchMode] selected. */
internal fun withWebSearchMode(
    settings: SessionSettings,
    webSearchMode: WebSearchMode,
): SessionSettings = settings.copy(webSearchMode = webSearchMode)

/**
 * Returns [settings] with [controls] pinned under [modelKey] and [webSearchMode] pinned when the
 * session has not chosen one yet, so later edits to model defaults leave existing sessions intact.
 */
internal fun pinModelRequest(
    settings: SessionSettings,
    modelKey: String,
    controls: List<ParamControl>,
    webSearchMode: WebSearchMode,
): SessionSettings {
    val pinnedModel = controls.associate { it.name to it.paramState() }
    val nextParams =
        if (pinnedModel.isEmpty()) settings.params else settings.params + (modelKey to pinnedModel)
    return SessionSettings(
        webSearchMode = settings.webSearchMode ?: webSearchMode,
        params = nextParams,
    )
}

/** Extracts the [ParamState] carried by this [ParamControl]'s [ParamControl.variant]. */
internal fun ParamControl.paramState(): ParamState =
    when (val kind = variant) {
        is ParamControlVariant.Bool -> kind.state
        is ParamControlVariant.Choice -> kind.state
        is ParamControlVariant.Int -> kind.state
        is ParamControlVariant.Float -> kind.state
        is ParamControlVariant.StringList -> kind.state
    }

/** The [ParamSurface.PILL] bool and choice controls shown above the model picker list. */
internal fun pillParams(controls: List<ParamControl>): List<ParamControl> =
    controls.filter { control ->
        control.meta.surface == ParamSurface.PILL &&
            (control.variant is ParamControlVariant.Bool ||
                control.variant is ParamControlVariant.Choice)
    }

/** Wire value of the first switched-on choice parameter among [pills], or null when none is on. */
internal fun pillLevel(pills: List<ParamControl>): String? = pills.firstNotNullOfOrNull { control ->
    val choice = control.variant as? ParamControlVariant.Choice ?: return@firstNotNullOfOrNull null
    val state = choice.state as? ParamState.Choice ?: return@firstNotNullOfOrNull null
    state.value.takeIf { state.on }
}

/**
 * Controls shown in the request parameters sheet: `PARAMS` controls plus `WEB` controls while
 * [webSearchMode] is [WebSearchMode.BUILTIN].
 */
internal fun paneParams(
    controls: List<ParamControl>,
    webSearchMode: WebSearchMode,
): List<ParamControl> = controls.filter { control ->
    control.meta.surface == ParamSurface.PARAMS ||
        (control.meta.surface == ParamSurface.WEB && webSearchMode == WebSearchMode.BUILTIN)
}

private fun normalizedParams(
    params: Map<String, Map<String, ParamState>>
): Map<String, Map<String, ParamState>> = params.filterValues { it.isNotEmpty() }

/** Explicit persistence lifecycle of one session key's request settings. */
internal sealed interface RequestSettingsState {
    data object Unknown : RequestSettingsState

    data class Stored(val settings: SessionSettings) : RequestSettingsState

    data class Saving(val settings: SessionSettings, val failing: Boolean) : RequestSettingsState

    data class Failed(val settings: SessionSettings) : RequestSettingsState

    data object Forgotten : RequestSettingsState
}

/** Per-key synchronization state owned by [SessionRequestSync]. */
internal class SessionRequestEntry {
    val queue = Mutex()
    var state: RequestSettingsState = RequestSettingsState.Unknown
    var revision = 0L
        private set

    val settings: SessionSettings
        get() =
            when (val current = state) {
                RequestSettingsState.Unknown,
                RequestSettingsState.Forgotten -> EMPTY_SESSION_SETTINGS
                is RequestSettingsState.Stored -> current.settings
                is RequestSettingsState.Saving -> current.settings
                is RequestSettingsState.Failed -> current.settings
            }

    val isFailing: Boolean
        get() =
            when (val current = state) {
                is RequestSettingsState.Saving -> current.failing
                is RequestSettingsState.Failed -> true
                RequestSettingsState.Unknown,
                is RequestSettingsState.Stored,
                RequestSettingsState.Forgotten -> false
            }

    fun revise(): Long = ++revision

    fun passOutcome(failing: Boolean) {
        val saving = state as? RequestSettingsState.Saving ?: return
        state = saving.copy(failing = failing)
    }
}
