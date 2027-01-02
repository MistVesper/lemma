package io.github.mistvesper.lemma.ui.model

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ModelChoice
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.ModelBrandIcon
import io.github.mistvesper.lemma.ui.components.brandFallback
import io.github.mistvesper.lemma.ui.components.modelOffers
import io.github.mistvesper.lemma.ui.components.rememberModelBrand
import io.github.mistvesper.lemma.ui.components.shortLabel

/**
 * Bottom sheet for choosing the engine-persisted default model, offering automatic first-available
 * selection at the top followed by enabled models grouped by endpoint.
 */
@Composable
internal fun DefaultModelSheet(
    providers: List<Provider>,
    selection: ModelChoice?,
    onSelect: (ModelChoice?) -> Unit,
    onManageProviders: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val offers = remember(providers) { providers.modelOffers() }
    LemmaBottomSheet(
        onDismiss = onDismiss,
        modifier = modifier,
        title = stringResource(R.string.settings_default_model_label),
    ) {
        LazyColumn(
            modifier = Modifier.weight(1f, fill = false),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            item(key = "automatic") {
                AutomaticRow(selected = selection == null, onClick = { onSelect(null) })
            }
            if (offers.isEmpty()) {
                item(key = "empty") {
                    Text(
                        text = stringResource(R.string.session_no_enabled_models),
                        style = LemmaTheme.typography.body,
                        color = LemmaTheme.colors.textSecondary,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth().padding(vertical = 20.dp),
                    )
                }
            }
            offers.forEach { offer ->
                val endpointId = offer.endpoint.id
                item(key = "header_$endpointId") {
                    OfferHeader(
                        provider = offer.provider.name,
                        apiFormat = offer.endpoint.apiFormat.shortLabel(),
                    )
                }
                items(offer.models, key = { "$endpointId/${it.id}" }) { model ->
                    val option = ModelChoice(endpointId, model.id)
                    DefaultModelRow(
                        model = model,
                        baseUrl = offer.endpoint.baseUrl,
                        selected = option == selection,
                        onClick = { onSelect(option) },
                    )
                }
            }
        }
        Spacer(modifier = Modifier.height(12.dp))
        LemmaButton(
            text = stringResource(R.string.session_manage_providers),
            onClick = onManageProviders,
            modifier = Modifier.fillMaxWidth(),
            variant = LemmaButtonVariant.Secondary,
        )
    }
}

@Composable
private fun AutomaticRow(selected: Boolean, onClick: () -> Unit) {
    Row(
        modifier =
            Modifier.fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(LemmaTheme.shapes.md)
                .background(if (selected) LemmaTheme.colors.selected else Color.Transparent)
                .selectable(selected = selected, onClick = onClick, role = Role.RadioButton)
                .padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = stringResource(R.string.settings_default_model_automatic),
            style = LemmaTheme.typography.body,
            color = LemmaTheme.colors.text,
            modifier = Modifier.weight(1f),
        )
        if (selected) {
            Icon(
                painter = painterResource(R.drawable.icon_check),
                contentDescription = null,
                tint = LemmaTheme.colors.primary,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}

@Composable
private fun OfferHeader(provider: String, apiFormat: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = provider,
            style = LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
            color = LemmaTheme.colors.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Text(
            text = apiFormat,
            style = LemmaTheme.typography.caption,
            color = LemmaTheme.colors.textTertiary,
            maxLines = 1,
        )
    }
}

@Composable
private fun DefaultModelRow(
    model: Model,
    baseUrl: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier =
            Modifier.fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(LemmaTheme.shapes.md)
                .background(if (selected) LemmaTheme.colors.selected else Color.Transparent)
                .selectable(selected = selected, onClick = onClick, role = Role.RadioButton)
                .padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ModelBrandIcon(
            brand = rememberModelBrand(model.vendor, model.id, baseUrl),
            fallback = brandFallback(model.id, model.name),
            size = 20.dp,
        )
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = model.name,
                style = LemmaTheme.typography.body,
                color = LemmaTheme.colors.text,
            )
            if (model.name != model.id) {
                Text(
                    text = model.id,
                    style = LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily),
                    color = LemmaTheme.colors.textTertiary,
                )
            }
        }
        if (selected) {
            Icon(
                painter = painterResource(R.drawable.icon_check),
                contentDescription = null,
                tint = LemmaTheme.colors.primary,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}
