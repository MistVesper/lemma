package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.core.ParamSpec
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.controlSurface
import io.github.mistvesper.lemma.ui.components.settingsCard

private const val VENDOR_BADGE_BACKGROUND_ALPHA = 0.14f

/** Localized feature label with its mono wire path badge and any vendor badges. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun FeatureSummary(meta: FeatureSummaryMeta, modifier: Modifier = Modifier) {
    FlowRow(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = featureLabelText(meta.key),
            style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
            color = LemmaTheme.colors.text,
        )
        Text(
            text = meta.wire,
            style = LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily),
            color = LemmaTheme.colors.textSecondary,
            modifier =
                Modifier.clip(LemmaTheme.shapes.sm)
                    .background(LemmaTheme.colors.fill)
                    .padding(horizontal = 6.dp, vertical = 2.dp),
        )
        VendorBadges(vendors = meta.vendors)
    }
}

/** Tinted badges for vendors implementing a feature outside the base API specification. */
@Composable
internal fun VendorBadges(vendors: List<String>, modifier: Modifier = Modifier) {
    if (vendors.isEmpty()) return
    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        vendors.forEach { vendor ->
            val spec = vendorBadgeSpec(vendor) ?: return@forEach
            val tint = spec.tone.color()
            Text(
                text = stringResource(spec.labelRes),
                style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
                color = tint,
                modifier =
                    Modifier.clip(LemmaTheme.shapes.sm)
                        .background(tint.copy(alpha = VENDOR_BADGE_BACKGROUND_ALPHA))
                        .padding(horizontal = 6.dp, vertical = 2.dp),
            )
        }
    }
}

/** Unmounted optional web capabilities and request parameters rendered as tappable mount chips. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun FeaturePool(
    entries: List<ExtendedFeatureEntry>,
    onMount: (ExtendedFeatureEntry) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (entries.isEmpty()) return
    FlowRow(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        entries.forEach { entry ->
            val label = featureLabelText(entry.meta.key)
            val mountLabel = stringResource(R.string.provider_mount_feature, label)
            val interactionSource = remember { MutableInteractionSource() }
            Row(
                modifier =
                    Modifier.heightIn(min = 48.dp)
                        .controlSurface(interactionSource, LemmaTheme.shapes.lg)
                        .clickable(
                            interactionSource = interactionSource,
                            indication = LocalIndication.current,
                            role = Role.Button,
                            onClick = { onMount(entry) },
                        )
                        .semantics { contentDescription = mountLabel }
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    painter = painterResource(R.drawable.icon_plus),
                    contentDescription = null,
                    tint = LemmaTheme.colors.textSecondary,
                    modifier = Modifier.size(16.dp),
                )
                Text(
                    text = label,
                    style = LemmaTheme.typography.small,
                    color = LemmaTheme.colors.text,
                )
                VendorBadges(vendors = entry.meta.vendors)
            }
        }
    }
}

/** A mounted web capability or request parameter card with domain fields and unmount button. */
@Composable
internal fun ModelFeatureCard(
    meta: FeatureSummaryMeta,
    param: Pair<ParamSpec, ParamCatalogItem>?,
    onChangeParam: ((ParamSpec) -> Unit)?,
    onUnmount: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val label = featureLabelText(meta.key)
    Column(
        modifier = modifier.fillMaxWidth().settingsCard().padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FeatureSummary(meta = meta, modifier = Modifier.weight(1f))
            LemmaIconButton(
                icon = R.drawable.icon_x,
                contentDescription = stringResource(R.string.provider_unmount_feature, label),
                onClick = onUnmount,
                tint = LemmaTheme.colors.textSecondary,
            )
        }
        if (param != null && onChangeParam != null) {
            ModelParamDomainFields(
                spec = param.first,
                catalog = param.second,
                onChange = onChangeParam,
            )
        }
    }
}
