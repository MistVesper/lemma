package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme

/** A form field: [label] and any [description] above the control, [error] below it when set. */
@Composable
fun LemmaField(
    label: String,
    modifier: Modifier = Modifier,
    description: String? = null,
    error: String? = null,
    content: @Composable () -> Unit,
) {
    Column(modifier = modifier.fillMaxWidth()) {
        Text(
            text = label,
            style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.Medium),
            color = LemmaTheme.colors.text,
        )
        if (description != null) {
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = description,
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.textSecondary,
            )
        }
        Spacer(modifier = Modifier.height(8.dp))
        content()
        if (error != null) {
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = error,
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.danger,
            )
        }
    }
}
