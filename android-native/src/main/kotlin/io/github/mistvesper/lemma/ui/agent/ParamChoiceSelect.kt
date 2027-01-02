package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ParamControl
import io.github.mistvesper.lemma.core.ParamControlVariant
import io.github.mistvesper.lemma.core.ParamState
import io.github.mistvesper.lemma.ui.components.WireSelectOption
import io.github.mistvesper.lemma.ui.components.WireValueSelect
import io.github.mistvesper.lemma.ui.components.wireOptionText

/** Picks the wire value a bool or choice [ParamControl] sends, or "Not sent" to switch it off. */
@Composable
internal fun ParamChoiceSelect(
    param: ParamControl,
    label: String,
    onChange: (ParamState) -> Unit,
    modifier: Modifier = Modifier,
) {
    val unsetLabel = stringResource(R.string.provider_not_sent)
    when (val variant = param.variant) {
        is ParamControlVariant.Bool -> {
            val state = variant.state as? ParamState.Bool ?: return
            WireValueSelect(
                label = label,
                value = state.value.takeIf { state.on },
                options =
                    listOf(true, false).map {
                        WireSelectOption(it, wireOptionText(param.name, it.toString()))
                    },
                unsetLabel = unsetLabel,
                onValueChange = { next ->
                    onChange(
                        if (next == null) state.copy(on = false)
                        else ParamState.Bool(on = true, value = next)
                    )
                },
                modifier = modifier,
            )
        }
        is ParamControlVariant.Choice -> {
            val state = variant.state as? ParamState.Choice ?: return
            WireValueSelect(
                label = label,
                value = state.value.takeIf { state.on },
                options =
                    variant.values.map { WireSelectOption(it, wireOptionText(param.name, it)) },
                unsetLabel = unsetLabel,
                onValueChange = { next ->
                    onChange(
                        if (next == null) state.copy(on = false)
                        else ParamState.Choice(on = true, value = next)
                    )
                },
                modifier = modifier,
            )
        }
        is ParamControlVariant.Int,
        is ParamControlVariant.Float,
        is ParamControlVariant.StringList -> Unit
    }
}
