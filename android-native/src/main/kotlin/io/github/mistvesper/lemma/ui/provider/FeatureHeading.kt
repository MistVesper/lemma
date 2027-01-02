package io.github.mistvesper.lemma.ui.provider

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ExtensionScope
import io.github.mistvesper.lemma.core.KnownVendor
import io.github.mistvesper.lemma.surface.ResolvedVendor
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.ModelBrandIcon
import io.github.mistvesper.lemma.ui.components.brand
import io.github.mistvesper.lemma.ui.components.known

private val TAG_ICON_SIZE = 13.dp

/**
 * The name of a capability or parameter with tags of who accepts it: each vendor, the one of the
 * edited model ([currentVendor]) first and in the text color, or a generic or legacy scope.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun FeatureHeading(
    meta: FeatureMeta,
    currentVendor: ResolvedVendor?,
    modifier: Modifier = Modifier,
    style: TextStyle = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
) {
    FlowRow(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = featureLabelText(meta.key),
            style = style,
            color = LemmaTheme.colors.text,
        )
        when (val scope = meta.scope) {
            ExtensionScope.Standard -> Unit
            ExtensionScope.Generic ->
                IconTag(
                    icon = R.drawable.icon_layers,
                    label = stringResource(R.string.provider_vendor_generic),
                )
            ExtensionScope.Legacy ->
                IconTag(
                    icon = R.drawable.icon_history,
                    label = stringResource(R.string.provider_vendor_legacy),
                )
            is ExtensionScope.Vendors -> {
                val current = currentVendor?.known
                scope.v1.sortedWith(compareBy({ it != current }, { it.ordinal })).forEach {
                    VendorTag(vendor = it, isCurrent = it == current)
                }
            }
        }
    }
}

@Composable
private fun VendorTag(vendor: KnownVendor, isCurrent: Boolean) {
    val label = stringResource(vendor.labelRes)
    val color = if (isCurrent) LemmaTheme.colors.text else LemmaTheme.colors.textSecondary
    ScopeTag(label = label, color = color) {
        ModelBrandIcon(
            brand = vendor.brand,
            fallback = label,
            size = TAG_ICON_SIZE,
            monochrome = true,
            tint = color,
        )
    }
}

@Composable
private fun IconTag(@DrawableRes icon: Int, label: String) {
    val color = LemmaTheme.colors.textSecondary
    ScopeTag(label = label, color = color) {
        Icon(
            painter = painterResource(icon),
            contentDescription = null,
            tint = color,
            modifier = Modifier.size(TAG_ICON_SIZE),
        )
    }
}

@Composable
private fun ScopeTag(label: String, color: Color, icon: @Composable () -> Unit) {
    Row(
        modifier =
            Modifier.clip(LemmaTheme.shapes.sm)
                .background(LemmaTheme.colors.fill)
                .padding(horizontal = 6.dp, vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        icon()
        Text(
            text = label,
            style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
            color = color,
            maxLines = 1,
        )
    }
}

/**
 * The framed request field [path]: the parents stay muted and shorten first, and the last segment,
 * with any value it takes, stands out.
 */
@Composable
internal fun WirePath(path: String, modifier: Modifier = Modifier) {
    val leafAt = path.substringBefore(": ").lastIndexOf('.') + 1
    val style = LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily)
    Row(
        modifier =
            modifier
                .border(1.dp, LemmaTheme.colors.outline, LemmaTheme.shapes.sm)
                .padding(horizontal = 6.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leafAt > 0) {
            Text(
                text = path.take(leafAt),
                style = style,
                color = LemmaTheme.colors.textTertiary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
        }
        Text(
            text = path.drop(leafAt),
            style = style,
            color = LemmaTheme.colors.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
