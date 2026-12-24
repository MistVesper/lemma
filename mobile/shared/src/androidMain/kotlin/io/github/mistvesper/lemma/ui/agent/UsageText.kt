package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Composable
import io.github.mistvesper.lemma.core.Usage
import io.github.mistvesper.lemma.surface.SurfaceStatus
import lemma.mobile.shared.generated.resources.Res
import lemma.mobile.shared.generated.resources.session_usage_context
import lemma.mobile.shared.generated.resources.session_usage_tokens
import org.jetbrains.compose.resources.stringResource

/** The input and output tokens of [usage] in one line. */
@Composable
internal fun usageText(usage: Usage): String =
    stringResource(
        Res.string.session_usage_tokens,
        formatTokens(usage.input),
        formatTokens(usage.output),
    )

/**
 * The part of [contextWindow] the active path of a session with [status] fills; null while either
 * number is unknown.
 */
@Composable
internal fun contextText(status: SurfaceStatus, contextWindow: Long?): String? {
    val used = status.contextTokens
    if (used == null || contextWindow == null) return null
    return stringResource(
        Res.string.session_usage_context,
        formatTokens(used),
        formatTokens(contextWindow),
    )
}

/**
 * What sums up the usage of a session with [status]: its [contextText], else its tokens in total;
 * null while no reply reported any.
 */
@Composable
internal fun usageSummary(status: SurfaceStatus, contextWindow: Long?): String? =
    contextText(status, contextWindow) ?: status.totalUsage?.let { usageText(it) }
