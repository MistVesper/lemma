package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.ModelBrandIcon
import io.github.mistvesper.lemma.ui.components.vendorBrand

/** The name of a capability or parameter with neutral tags of the vendors that implement it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun FeatureHeading(
    meta: FeatureMeta,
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
        SCOPE_LABELS.filter { it.value in meta.vendors }.forEach { ScopeTag(it) }
    }
}

/** A gray tag naming [scope], with a compact brand mark when it is a vendor. */
@Composable
private fun ScopeTag(scope: ModelVendorOption) {
    val label = stringResource(scope.labelRes)
    val brand = vendorBrand(scope.value)
    Row(
        modifier =
            Modifier.clip(LemmaTheme.shapes.sm)
                .background(LemmaTheme.colors.fill)
                .padding(horizontal = 6.dp, vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (brand != null) ModelBrandIcon(brand = brand, fallback = label, size = 13.dp)
        Text(
            text = label,
            style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
            color = LemmaTheme.colors.textSecondary,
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
