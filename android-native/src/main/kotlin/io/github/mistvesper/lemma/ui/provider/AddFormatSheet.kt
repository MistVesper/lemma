package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.label

/**
 * The sheet of the API formats the provider of [addition] lacks, shown while it has one; tapping a
 * format adds its endpoint, whose ID [onOpenEndpoint] receives.
 */
@Composable
internal fun AddFormatSheet(addition: FormatAddition, onOpenEndpoint: (String) -> Unit) {
    val added = addition.addedEndpointId
    SideEffect(added) {
        added?.let {
            addition.finish()
            onOpenEndpoint(it)
        }
    }
    val formats = addition.provider?.missingFormats ?: return
    LemmaBottomSheet(
        onDismiss = addition::close,
        title = stringResource(R.string.provider_add_format),
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
        ) {
            formats.forEachIndexed { index, format ->
                SegmentedListItem(
                    onClick = { addition.add(format) },
                    shapes = ListItemDefaults.segmentedShapes(index = index, count = formats.size),
                    modifier = Modifier.fillMaxWidth(),
                    enabled = !addition.adding,
                    trailingContent = {
                        Icon(
                            painter = painterResource(R.drawable.icon_plus),
                            contentDescription = null,
                            tint = LemmaTheme.colors.textTertiary,
                            modifier = Modifier.size(20.dp),
                        )
                    },
                    colors =
                        ListItemDefaults.segmentedColors(
                            containerColor = LemmaTheme.colors.fill,
                            disabledContainerColor = LemmaTheme.colors.fill,
                        ),
                ) {
                    Text(
                        text = format.label(),
                        style = LemmaTheme.typography.body,
                        color = LemmaTheme.colors.text,
                    )
                }
            }
        }
        FailureNoticeText(addition.error)
    }
}
