package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.LemmaTextField

/** Editable metadata of a model draft: display name, vendor, release date, and context window. */
@Composable
internal fun ModelBasicFields(
    model: Model,
    baseUrl: String,
    onChange: (Model) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(20.dp)) {
        LemmaField(label = stringResource(R.string.provider_model_name)) {
            LemmaTextField(
                value = model.name,
                onValueChange = { onChange(model.copy(name = it)) },
                placeholder = model.id,
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            LemmaField(
                label = stringResource(R.string.provider_model_vendor),
                modifier = Modifier.weight(1f),
            ) {
                ModelVendorSelector(
                    modelId = model.id,
                    baseUrl = baseUrl,
                    vendor = model.vendor,
                    onChange = { onChange(model.copy(vendor = it)) },
                )
            }
            LemmaField(
                label = stringResource(R.string.provider_release_date),
                modifier = Modifier.weight(1f),
            ) {
                LemmaTextField(
                    value = model.releaseDate,
                    onValueChange = { onChange(model.copy(releaseDate = it)) },
                    placeholder = "YYYY-MM-DD",
                )
            }
        }
        ContextWindowField(
            value = model.contextWindow,
            onChange = { onChange(model.copy(contextWindow = it)) },
        )
    }
}
