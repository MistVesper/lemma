package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.surface.ModelChoice
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaBottomSheet
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.ModelBrand
import io.github.mistvesper.lemma.ui.components.ModelBrandIcon
import io.github.mistvesper.lemma.ui.components.label
import io.github.mistvesper.lemma.ui.components.modelBrand

/**
 * A sheet of the models of the enabled endpoints of [providers], grouped by endpoint, with
 * [selection] checked, and a button that leads to the provider settings. A group names its API
 * format when its provider has several enabled endpoints.
 */
@Composable
internal fun ModelPickerSheet(
    providers: List<Provider>,
    selection: ModelChoice?,
    onSelect: (ModelChoice) -> Unit,
    onManageProviders: () -> Unit,
    onDismiss: () -> Unit,
) {
    LemmaBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.session_select_model),
    ) {
        LazyColumn(
            modifier = Modifier.weight(1f, fill = false),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            providers.forEach { provider ->
                val enabled = provider.endpoints.filter { it.enabled }
                enabled.forEach { endpoint ->
                    item(key = "header_${endpoint.id}") {
                        Text(
                            text =
                                if (enabled.size == 1) provider.name
                                else "${provider.name} · ${endpoint.apiFormat.label()}",
                            style =
                                LemmaTheme.typography.caption.copy(fontWeight = FontWeight.Medium),
                            color = LemmaTheme.colors.textTertiary,
                            modifier = Modifier.padding(vertical = 4.dp),
                        )
                    }
                    val offered = endpoint.models.filter { it.enabled }
                    items(offered, key = { "${endpoint.id}/${it.id}" }) { model ->
                        val option = ModelChoice(endpoint.id, model.id)
                        ModelRow(
                            brand = modelBrand(model.vendor, model.id),
                            name = model.id,
                            selected = option == selection,
                            onClick = { onSelect(option) },
                        )
                    }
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
private fun ModelRow(
    brand: ModelBrand?,
    name: String,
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
        ModelBrandIcon(brand = brand, fallback = name, size = 20.dp)
        Text(
            text = name,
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
