package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenu
import io.github.mistvesper.lemma.ui.components.ModelBrandIcon
import io.github.mistvesper.lemma.ui.components.controlSurface
import io.github.mistvesper.lemma.ui.components.modelBrand
import io.github.mistvesper.lemma.ui.components.vendorBrand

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
    val interactionSource = remember { MutableInteractionSource() }
    val detected =
        modelBrand(vendor = "", id = modelId, baseUrl = baseUrl)?.let(::brandLabel)?.let {
            stringResource(it)
        }
    val autoLabel =
        listOfNotNull(stringResource(R.string.provider_vendor_auto), detected).joinToString(" · ")
    val vendorLabel = stringResource(R.string.provider_model_vendor)
    val knownLabels = KNOWN_MODEL_VENDORS.associate { it.value to stringResource(it.labelRes) }
    val selectedLabel = if (vendor.isEmpty()) autoLabel else knownLabels[vendor] ?: vendor
    val hasCustomVendor = vendor.isNotEmpty() && vendor !in knownLabels

    Box(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier =
                Modifier.fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .controlSurface(interactionSource, LemmaTheme.shapes.lg)
                    .clickable(
                        interactionSource = interactionSource,
                        indication = LocalIndication.current,
                        role = Role.DropdownList,
                        onClick = { expanded = true },
                    )
                    .semantics { contentDescription = "$vendorLabel: $selectedLabel" }
                    .padding(horizontal = 14.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (vendor.isNotEmpty()) {
                ModelBrandIcon(
                    brand = vendorBrand(vendor),
                    fallback = selectedLabel,
                    size = 18.dp,
                )
            }
            Text(
                text = selectedLabel,
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Icon(
                painter = painterResource(R.drawable.icon_chevron_down),
                contentDescription = null,
                tint = LemmaTheme.colors.textSecondary,
                modifier = Modifier.size(16.dp),
            )
        }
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
            KNOWN_MODEL_VENDORS.forEach { option ->
                val label = stringResource(option.labelRes)
                VendorMenuItem(
                    vendor = option.value,
                    label = label,
                    selected = vendor == option.value,
                    onClick = {
                        expanded = false
                        onChange(option.value)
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
                    ModelBrandIcon(brand = vendorBrand(vendor), fallback = label, size = 18.dp)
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
