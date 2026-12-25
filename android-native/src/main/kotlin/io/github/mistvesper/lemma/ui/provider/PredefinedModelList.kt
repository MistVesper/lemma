package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.theme.LemmaTheme

@Composable
internal fun PredefinedModelList(models: List<Model>, modifier: Modifier = Modifier) {
    Column(modifier = modifier.fillMaxWidth()) {
        Text(
            text = stringResource(R.string.provider_model_list),
            style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
            color = LemmaTheme.colors.foreground,
        )
        Text(
            text = stringResource(R.string.provider_models_read_only),
            style = LemmaTheme.typography.caption,
            color = LemmaTheme.colors.subtleForeground,
            modifier = Modifier.padding(top = 4.dp, bottom = 12.dp),
        )
        ModelFeatureList(models = models)
    }
}
