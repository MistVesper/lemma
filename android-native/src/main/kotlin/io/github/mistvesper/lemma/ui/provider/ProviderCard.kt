package io.github.mistvesper.lemma.ui.provider

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.core.ProviderEndpoint
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.rowTitle
import io.github.mistvesper.lemma.ui.components.LemmaDisclosureChevron
import io.github.mistvesper.lemma.ui.components.ModelBrandIcon
import io.github.mistvesper.lemma.ui.components.brand
import io.github.mistvesper.lemma.ui.components.disclosureSemantics
import io.github.mistvesper.lemma.ui.components.settingsRowColors
import io.github.mistvesper.lemma.ui.components.shortLabel
import io.github.mistvesper.lemma.uniffi.resolveProviderVendor

private val BRAND_SIZE = 24.dp

/**
 * One [provider] of the list. A provider with one endpoint is a row that opens it; one with several
 * is a header that calls [onToggle] above a row per endpoint, which show while [expanded]. A custom
 * provider with several endpoints also offers the formats it lacks through [onAddFormat].
 */
@Composable
internal fun ProviderCard(
    provider: Provider,
    expanded: Boolean,
    onToggle: () -> Unit,
    onOpenEndpoint: (String) -> Unit,
    onAddFormat: () -> Unit,
    modifier: Modifier = Modifier,
) {
    if (provider.endpoints.size == 1) {
        val endpoint = provider.endpoints.single()
        SegmentedListItem(
            onClick = { onOpenEndpoint(endpoint.id) },
            shapes = ListItemDefaults.segmentedShapes(index = 0, count = 1),
            modifier = modifier.fillMaxWidth(),
            leadingContent = { ProviderBrand(provider) },
            trailingContent = { EndpointStatus(endpoint.enabled) },
            colors = settingsRowColors(),
        ) {
            ProviderName(provider.name)
        }
    } else {
        ProviderEndpointGroup(
            provider = provider,
            expanded = expanded,
            onToggle = onToggle,
            onOpenEndpoint = onOpenEndpoint,
            onAddFormat = onAddFormat,
            modifier = modifier,
        )
    }
}

@Composable
private fun ProviderEndpointGroup(
    provider: Provider,
    expanded: Boolean,
    onToggle: () -> Unit,
    onOpenEndpoint: (String) -> Unit,
    onAddFormat: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val motion = MaterialTheme.motionScheme
    val extensible = provider.missingFormats.isNotEmpty()
    val rowCount = 1 + provider.endpoints.size + if (extensible) 1 else 0
    val enabledCount = provider.endpoints.count { it.enabled }
    Column(modifier = modifier.fillMaxWidth()) {
        SegmentedListItem(
            onClick = onToggle,
            shapes =
                ListItemDefaults.segmentedShapes(index = 0, count = if (expanded) rowCount else 1),
            modifier = Modifier.fillMaxWidth().disclosureSemantics(expanded, onToggle),
            leadingContent = { ProviderBrand(provider) },
            trailingContent = {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (!expanded && enabledCount > 0) {
                        EnabledRatio(enabledCount, provider.endpoints.size)
                    }
                    LemmaDisclosureChevron(expanded = expanded, size = 18.dp)
                }
            },
            colors = settingsRowColors(),
        ) {
            ProviderName(provider.name)
        }
        AnimatedVisibility(
            visible = expanded,
            enter =
                expandVertically(motion.defaultEffectsSpec()) + fadeIn(motion.fastEffectsSpec()),
            exit =
                shrinkVertically(motion.defaultEffectsSpec()) + fadeOut(motion.fastEffectsSpec()),
        ) {
            Column(
                modifier = Modifier.padding(top = ListItemDefaults.SegmentedGap),
                verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
            ) {
                provider.endpoints.forEachIndexed { index, endpoint ->
                    EndpointRow(
                        endpoint = endpoint,
                        index = index + 1,
                        count = rowCount,
                        onClick = { onOpenEndpoint(endpoint.id) },
                    )
                }
                if (extensible) AddFormatRow(count = rowCount, onClick = onAddFormat)
            }
        }
    }
}

@Composable
private fun EndpointRow(endpoint: ProviderEndpoint, index: Int, count: Int, onClick: () -> Unit) {
    SegmentedListItem(
        onClick = onClick,
        shapes = ListItemDefaults.segmentedShapes(index = index, count = count),
        modifier = Modifier.fillMaxWidth(),
        leadingContent = { Spacer(modifier = Modifier.width(BRAND_SIZE)) },
        trailingContent = { EndpointStatus(endpoint.enabled) },
        colors = settingsRowColors(),
    ) {
        Text(
            text = endpoint.apiFormat.shortLabel(),
            style = LemmaTheme.typography.body,
            color = LemmaTheme.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** The last of the [count] rows of a custom provider, which adds an endpoint. */
@Composable
private fun AddFormatRow(count: Int, onClick: () -> Unit) {
    SegmentedListItem(
        onClick = onClick,
        shapes = ListItemDefaults.segmentedShapes(index = count - 1, count = count),
        modifier = Modifier.fillMaxWidth(),
        leadingContent = { Spacer(modifier = Modifier.width(BRAND_SIZE)) },
        colors = settingsRowColors(),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painter = painterResource(R.drawable.icon_plus),
                contentDescription = null,
                tint = LemmaTheme.colors.textSecondary,
                modifier = Modifier.size(16.dp),
            )
            Text(
                text = stringResource(R.string.provider_add_format),
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.textSecondary,
            )
        }
    }
}

@Composable
private fun ProviderBrand(provider: Provider) {
    val brand =
        remember(provider.id, provider.name) {
            resolveProviderVendor(provider.id, provider.name)?.brand
        }
    ModelBrandIcon(
        brand = brand,
        fallback = provider.name,
        size = BRAND_SIZE,
    )
}

@Composable
private fun ProviderName(name: String) {
    Text(
        text = name,
        style = LemmaTheme.typography.rowTitle,
        color = LemmaTheme.colors.text,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

/** How many of [total] endpoints are enabled, in digits of one width. */
@Composable
private fun EnabledRatio(enabled: Int, total: Int) {
    Text(
        text = "$enabled/$total",
        style = LemmaTheme.typography.caption.copy(fontFeatureSettings = "tnum"),
        color = LemmaTheme.colors.textSecondary,
        maxLines = 1,
        modifier =
            Modifier.clip(LemmaTheme.shapes.xl)
                .background(LemmaTheme.colors.fill)
                .padding(horizontal = 8.dp, vertical = 2.dp),
    )
}

@Composable
private fun EndpointStatus(enabled: Boolean) {
    Row(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text =
                stringResource(
                    if (enabled) R.string.provider_status_enabled
                    else R.string.provider_status_disabled
                ),
            style = LemmaTheme.typography.caption,
            color = if (enabled) LemmaTheme.colors.success else LemmaTheme.colors.textTertiary,
            maxLines = 1,
        )
        Icon(
            painter = painterResource(R.drawable.icon_chevron_right),
            contentDescription = null,
            tint = LemmaTheme.colors.textTertiary,
            modifier = Modifier.size(20.dp),
        )
    }
}
