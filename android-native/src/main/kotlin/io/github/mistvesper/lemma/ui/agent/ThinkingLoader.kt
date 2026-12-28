package io.github.mistvesper.lemma.ui.agent

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.ui.components.LemmaSpinner

/** Shows that the model works on a reply step that has nothing to show yet. */
@Composable
internal fun ThinkingLoader() {
    Box(modifier = Modifier.heightIn(min = 32.dp), contentAlignment = Alignment.CenterStart) {
        LemmaSpinner()
    }
}
