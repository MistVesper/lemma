package io.github.mistvesper.lemma.ui.components

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.collapse
import androidx.compose.ui.semantics.expand
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme

/** Makes the element a button that shows or hides content, announcing whether it is [expanded]. */
fun Modifier.lemmaDisclosure(expanded: Boolean, onToggle: () -> Unit): Modifier =
    clickable(role = Role.Button, onClick = onToggle).disclosureSemantics(expanded, onToggle)

/**
 * Announces an element that calls [onToggle] on its own clicks as one that shows or hides content,
 * and whether it is [expanded].
 */
internal fun Modifier.disclosureSemantics(expanded: Boolean, onToggle: () -> Unit): Modifier =
    semantics {
        if (expanded) {
            collapse {
                onToggle()
                true
            }
        } else {
            expand {
                onToggle()
                true
            }
        }
    }

/** A chevron that points down while collapsed and turns up once [expanded]. */
@Composable
fun LemmaDisclosureChevron(
    expanded: Boolean,
    modifier: Modifier = Modifier,
    size: Dp = 14.dp,
    tint: Color = LemmaTheme.colors.textTertiary,
) {
    val rotation by
        animateFloatAsState(
            if (expanded) 180f else 0f,
            MaterialTheme.motionScheme.fastSpatialSpec(),
        )
    Icon(
        painter = painterResource(R.drawable.icon_chevron_down),
        contentDescription = null,
        tint = tint,
        modifier = modifier.size(size).rotate(rotation),
    )
}
