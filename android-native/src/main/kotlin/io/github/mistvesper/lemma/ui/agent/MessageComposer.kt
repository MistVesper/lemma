package io.github.mistvesper.lemma.ui.agent

import androidx.annotation.StringRes
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.WebSearchMode
import io.github.mistvesper.lemma.surface.ComposerControl
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaInput
import io.github.mistvesper.lemma.ui.components.controlSurface

/**
 * The composer box: the [header] sections that take over its top, the message field, and a footer
 * holding the [modelLabel] button, hidden when null, that opens the model picker and shows any
 * [modelProtocolBadge] after the label, a steer action while [turnRunning] with non-blank text, and
 * the send button, which queues a follow-up while [turnRunning]; both need a model, told by
 * [hasModel]. A set [onStop] turns the send button into one that stops the turn. While no provider
 * offers a model, a set [onSetUpProvider] leads to the provider settings from a button in place of
 * the model. Unless [enabled], as while the session loads, the field takes no text and nothing can
 * be sent. Without [control] everything below the [header] is locked until a tap calls
 * [onTakeControl], and the field takes the focus once the control arrives.
 */
@Composable
internal fun MessageComposer(
    value: String,
    onValueChange: (String) -> Unit,
    control: ComposerControl,
    onTakeControl: () -> Unit,
    turnRunning: Boolean,
    hasModel: Boolean,
    onSend: () -> Unit,
    onSteer: () -> Unit,
    onStop: (() -> Unit)?,
    modelLabel: String?,
    modelProtocolBadge: String?,
    webSearchMode: WebSearchMode,
    builtinWebSearch: Boolean,
    onWebSearchModeChange: (WebSearchMode) -> Unit,
    onOpenRequestParams: () -> Unit,
    onOpenModelPicker: () -> Unit,
    onSetUpProvider: (() -> Unit)?,
    focusRequester: FocusRequester,
    enabled: Boolean = true,
    header: @Composable ColumnScope.() -> Unit,
) {
    val isActive = control == ComposerControl.ACTIVE
    val canSend = enabled && isActive && hasModel && value.isNotBlank()
    val haptics = LocalHapticFeedback.current
    var awaitsControl by remember { mutableStateOf(false) }
    SideEffect(control) {
        if (isActive && awaitsControl) focusRequester.requestFocus()
        awaitsControl = control == ComposerControl.TAKING_CONTROL
    }
    LemmaInput(
        value = value,
        onValueChange = onValueChange,
        placeholder =
            stringResource(
                if (onSetUpProvider == null) R.string.session_input_placeholder
                else R.string.session_no_model_placeholder
            ),
        actionIcon = if (onStop == null) R.drawable.icon_arrow_up else R.drawable.icon_stop,
        actionDescription =
            stringResource(actionLabel(stops = onStop != null, turnRunning = turnRunning)),
        actionEnabled = onStop != null || canSend,
        onAction = onStop ?: onSend,
        focusRequester = focusRequester,
        overlay = composerLock(enabled, control, onTakeControl),
        header = header,
        modifier = Modifier.padding(start = 8.dp, end = 8.dp, top = 8.dp, bottom = 12.dp),
        enabled = enabled,
    ) {
        ComposerFooterControls(
            hasModel = hasModel,
            controlsEnabled = enabled && isActive,
            modelLabel = modelLabel,
            modelProtocolBadge = modelProtocolBadge,
            webSearchMode = webSearchMode,
            builtinWebSearch = builtinWebSearch,
            onWebSearchModeChange = onWebSearchModeChange,
            onOpenRequestParams = onOpenRequestParams,
            onOpenModelPicker = onOpenModelPicker,
            onSetUpProvider = onSetUpProvider,
            modifier = Modifier.weight(1f),
        )
        if (turnRunning && canSend) {
            ComposerAction(
                text = stringResource(R.string.agent_steer),
                primary = false,
                onClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onSteer()
                },
            )
        }
    }
}

@Composable
private fun ComposerFooterControls(
    hasModel: Boolean,
    controlsEnabled: Boolean,
    modelLabel: String?,
    modelProtocolBadge: String?,
    webSearchMode: WebSearchMode,
    builtinWebSearch: Boolean,
    onWebSearchModeChange: (WebSearchMode) -> Unit,
    onOpenRequestParams: () -> Unit,
    onOpenModelPicker: () -> Unit,
    onSetUpProvider: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(0.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (hasModel) {
            ComposerPlusMenu(
                webSearchMode = webSearchMode,
                builtinWebSearch = builtinWebSearch,
                enabled = controlsEnabled,
                onWebSearchModeChange = onWebSearchModeChange,
                onOpenRequestParams = onOpenRequestParams,
            )
        }
        modelLabel?.let {
            ModelButton(label = it, badge = modelProtocolBadge, onClick = onOpenModelPicker)
        }
        onSetUpProvider?.let {
            ProviderSetupButton(
                label = stringResource(R.string.session_open_provider_settings),
                onClick = it,
            )
        }
    }
}

/** The layer that locks an [enabled] composer; null while this client has [control]. */
private fun composerLock(
    enabled: Boolean,
    control: ComposerControl,
    onTakeControl: () -> Unit,
): (@Composable BoxScope.() -> Unit)? =
    if (!enabled || control == ComposerControl.ACTIVE) {
        null
    } else {
        {
            ComposerLockOverlay(
                takingControl = control == ComposerControl.TAKING_CONTROL,
                onTakeControl = onTakeControl,
                modifier = Modifier.matchParentSize(),
            )
        }
    }

/** What the round button does: stop the turn while it [stops], else send the text. */
@StringRes
private fun actionLabel(stops: Boolean, turnRunning: Boolean): Int =
    when {
        stops -> R.string.agent_stop_short
        turnRunning -> R.string.agent_follow_up
        else -> R.string.session_send
    }

/** The button that opens the model picker; a long [label] is cut before the [badge]. */
@Composable
private fun ModelButton(label: String, badge: String?, onClick: () -> Unit) {
    val interactionSource = remember { MutableInteractionSource() }
    Row(
        modifier =
            Modifier.minimumInteractiveComponentSize()
                .widthIn(max = if (badge == null) 160.dp else 240.dp)
                .controlSurface(interactionSource, LemmaTheme.shapes.sm)
                .clickable(
                    interactionSource = interactionSource,
                    indication = LocalIndication.current,
                    role = Role.Button,
                    onClickLabel = stringResource(R.string.session_select_model),
                    onClick = onClick,
                )
                .padding(horizontal = 4.dp, vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = label,
            style = LemmaTheme.typography.caption,
            color = LemmaTheme.colors.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
        badge?.let {
            Text(
                text = it,
                style = LemmaTheme.typography.caption,
                color = LemmaTheme.colors.textSecondary,
                maxLines = 1,
                modifier =
                    Modifier.clip(LemmaTheme.shapes.sm)
                        .background(LemmaTheme.colors.surface)
                        .padding(horizontal = 4.dp),
            )
        }
    }
}

@Composable
private fun ProviderSetupButton(label: String, onClick: () -> Unit) {
    val interactionSource = remember { MutableInteractionSource() }
    Box(
        modifier =
            Modifier.minimumInteractiveComponentSize()
                .controlSurface(interactionSource, LemmaTheme.shapes.sm)
                .clickable(
                    interactionSource = interactionSource,
                    indication = LocalIndication.current,
                    role = Role.Button,
                    onClick = onClick,
                )
                .padding(horizontal = 10.dp, vertical = 4.dp)
    ) {
        Text(
            text = label,
            style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
            color = LemmaTheme.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
