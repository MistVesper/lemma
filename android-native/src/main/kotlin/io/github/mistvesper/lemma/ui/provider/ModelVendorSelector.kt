package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.KnownVendor
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenu
import io.github.mistvesper.lemma.ui.components.LemmaSelectTrigger
import io.github.mistvesper.lemma.ui.components.ModelBrandIcon
import io.github.mistvesper.lemma.ui.components.known
import io.github.mistvesper.lemma.ui.components.rememberModelBrand
import io.github.mistvesper.lemma.uniffi.resolveModelVendor

/**
 * Vendor selector with Auto-detect, which names the vendor found for [modelId] at [baseUrl], the
 * known model vendors, and an unlisted [vendor].
 */
@Composable
internal fun ModelVendorSelector(
    modelId: String,
    baseUrl: String,
    vendor: String,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    var expanded by remember { mutableStateOf(false) }
    val detected =
        remember(modelId, baseUrl) { resolveModelVendor("", modelId, baseUrl)?.known }
            ?.let { stringResource(it.labelRes) }
    val autoLabel =
        listOfNotNull(stringResource(R.string.provider_vendor_auto), detected).joinToString(" · ")
    val knownLabels = KnownVendor.entries.associate { it.slug to stringResource(it.labelRes) }
    val selectedLabel = if (vendor.isEmpty()) autoLabel else knownLabels[vendor] ?: vendor
    val hasCustomVendor = vendor.isNotEmpty() && vendor !in knownLabels

    Box(modifier = modifier.fillMaxWidth()) {
        LemmaSelectTrigger(
            label = stringResource(R.string.provider_model_vendor),
            selected = AnnotatedString(selectedLabel),
            onClick = { expanded = true },
            leadingContent =
                if (vendor.isEmpty()) {
                    null
                } else {
                    { VendorIcon(vendor = vendor, label = selectedLabel) }
                },
        )
        LemmaDropdownMenu(expanded = expanded, onDismiss = { expanded = false }) {
            VendorMenuItem(
                vendor = "",
                label = autoLabel,
                selected = vendor.isEmpty(),
                onClick = {
                    expanded = false
                    onChange("")
                },
            )
            knownLabels.forEach { (slug, label) ->
                VendorMenuItem(
                    vendor = slug,
                    label = label,
                    selected = vendor == slug,
                    onClick = {
                        expanded = false
                        onChange(slug)
                    },
                )
            }
            if (hasCustomVendor) {
                VendorMenuItem(
                    vendor = vendor,
                    label = vendor,
                    selected = true,
                    onClick = {
                        expanded = false
                        onChange(vendor)
                    },
                )
            }
        }
    }
}

@Composable
private fun VendorIcon(vendor: String, label: String) {
    ModelBrandIcon(
        brand = rememberModelBrand(vendor = vendor, id = "", baseUrl = ""),
        fallback = label,
        size = 18.dp,
    )
}

@Composable
private fun VendorMenuItem(
    vendor: String,
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    DropdownMenuItem(
        text = {
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (vendor.isNotEmpty()) {
                    VendorIcon(vendor = vendor, label = label)
                }
                Text(
                    text = label,
                    style = LemmaTheme.typography.body,
                    color = LemmaTheme.colors.text,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        },
        trailingIcon =
            if (selected) {
                {
                    Icon(
                        painter = painterResource(R.drawable.icon_check),
                        contentDescription = null,
                        tint = LemmaTheme.colors.primary,
                        modifier = Modifier.size(18.dp),
                    )
                }
            } else {
                null
            },
        onClick = onClick,
    )
}
