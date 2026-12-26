package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import io.github.mistvesper.lemma.theme.LemmaTheme

/**
 * The decorative mark of [brand] at [size], or a tile with the first letter of [fallback] for a
 * vendor without one.
 */
@Composable
internal fun ModelBrandIcon(
    brand: ModelBrand?,
    fallback: String,
    size: Dp,
    modifier: Modifier = Modifier,
) {
    if (brand == null) {
        Box(
            modifier =
                modifier.size(size).clip(LemmaTheme.shapes.sm).background(LemmaTheme.colors.fill),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = fallback.take(1).uppercase(),
                style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
                color = LemmaTheme.colors.textSecondary,
                modifier = Modifier.clearAndSetSemantics {},
            )
        }
    } else {
        Box(modifier = modifier.size(size)) {
            Image(
                painter = painterResource(brand.mark),
                contentDescription = null,
                colorFilter =
                    if (brand.followsText) ColorFilter.tint(LemmaTheme.colors.text) else null,
                modifier = Modifier.fillMaxSize(),
            )
            brand.accent?.let {
                Image(
                    painter = painterResource(it),
                    contentDescription = null,
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }
    }
}
