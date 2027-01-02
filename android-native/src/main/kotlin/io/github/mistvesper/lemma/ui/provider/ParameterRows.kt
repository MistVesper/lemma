package io.github.mistvesper.lemma.ui.provider

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ParamDomain
import io.github.mistvesper.lemma.surface.ResolvedVendor
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.rememberAnimationsEnabled
import io.github.mistvesper.lemma.ui.components.wireOptionText
import kotlinx.coroutines.delay

private const val HIGHLIGHT_HOLD_MILLIS = 600L

/**
 * A summary row per mounted parameter; tapping one calls [onOpen] with its key. The row of
 * [revealedKey] scrolls into view and lights up, then [onReveal] clears the key. Rows fade and
 * slide as parameters come and go, unless the system turns animations off.
 */
@Composable
internal fun ParameterRows(
    parameters: List<ParameterEntry>,
    currentVendor: ResolvedVendor?,
    revealedKey: String?,
    onReveal: () -> Unit,
    onOpen: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (parameters.isEmpty()) {
        Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
                text = stringResource(R.string.provider_empty_params),
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.textSecondary,
            )
        }
        return
    }
    val listState = rememberLazyListState()
    val animationsEnabled = rememberAnimationsEnabled()
    val highlight = remember { Animatable(0f) }
    val highlightSpec = MaterialTheme.motionScheme.slowEffectsSpec<Float>()
    val fadeSpec = MaterialTheme.motionScheme.fastEffectsSpec<Float>()
    val placementSpec = MaterialTheme.motionScheme.defaultEffectsSpec<IntOffset>()
    var highlightedKey by remember { mutableStateOf<String?>(null) }
    val currentOnReveal by rememberUpdatedState(onReveal)
    LaunchedEffect(revealedKey) {
        val index = parameters.indexOfFirst { it.meta.key == revealedKey }
        if (index < 0) return@LaunchedEffect
        listState.scrollToItem(index)
        if (animationsEnabled) {
            highlightedKey = revealedKey
            highlight.snapTo(1f)
            delay(HIGHLIGHT_HOLD_MILLIS)
            highlight.animateTo(0f, highlightSpec)
        }
        currentOnReveal()
    }
    LazyColumn(modifier = modifier.fillMaxSize(), state = listState) {
        items(parameters, key = { it.meta.key }) { entry ->
            val fill = LemmaTheme.colors.fill
            ParameterRow(
                entry = entry,
                currentVendor = currentVendor,
                onClick = { onOpen(entry.meta.key) },
                modifier =
                    Modifier.then(
                            if (animationsEnabled) {
                                Modifier.animateItem(fadeSpec, placementSpec, fadeSpec)
                            } else {
                                Modifier
                            }
                        )
                        .drawBehind {
                            if (entry.meta.key == highlightedKey) {
                                drawRect(color = fill, alpha = highlight.value)
                            }
                        },
            )
        }
    }
}

@Composable
private fun ParameterRow(
    entry: ParameterEntry,
    currentVendor: ResolvedVendor?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val value = defaultValueText(entry)
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = 72.dp)
                .clickable(role = Role.Button, onClick = onClick)
                .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterVertically),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FeatureHeading(
                meta = entry.meta,
                currentVendor = currentVendor,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = value ?: AnnotatedString(unsetSummary(entry)),
                style = LemmaTheme.typography.body,
                color =
                    if (value == null) LemmaTheme.colors.textSecondary else LemmaTheme.colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.widthIn(max = 152.dp),
            )
        }
        WirePath(path = entry.meta.wire)
    }
}

/** The default value the parameter of [entry] sends; null when it has none. */
@Composable
@ReadOnlyComposable
private fun defaultValueText(entry: ParameterEntry): AnnotatedString? =
    when (entry) {
        is ParameterEntry.Flag -> null
        is ParameterEntry.Param ->
            when (val domain = entry.spec?.domain) {
                is ParamDomain.Bool ->
                    domain.defaultValue?.let { wireOptionText(entry.meta.key, it.toString()) }
                is ParamDomain.Enum ->
                    domain.defaultValue?.let { wireOptionText(entry.meta.key, it) }
                is ParamDomain.IntRange -> domain.defaultValue?.let(::numberText)
                is ParamDomain.FloatRange -> domain.defaultValue?.let(::numberText)
                is ParamDomain.StringList,
                null -> null
            }
    }

private fun numberText(number: Number): AnnotatedString =
    AnnotatedString(number.toString(), SpanStyle(fontFamily = LemmaMonoFontFamily))

/** What stands in for a default value: a flag is on, a list has a length, the rest is not sent. */
@Composable
@ReadOnlyComposable
private fun unsetSummary(entry: ParameterEntry): String =
    when (entry) {
        is ParameterEntry.Flag -> stringResource(R.string.provider_status_enabled)
        is ParameterEntry.Param -> {
            val domain = entry.spec?.domain
            if (domain is ParamDomain.StringList) {
                "${stringResource(R.string.provider_max_sequences)} ${domain.maxItems}"
            } else {
                stringResource(R.string.provider_not_sent)
            }
        }
    }
