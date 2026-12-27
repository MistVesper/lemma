package io.github.mistvesper.lemma.ui.components

import androidx.compose.material3.ListItemColors
import androidx.compose.material3.ListItemDefaults
import androidx.compose.runtime.Composable
import io.github.mistvesper.lemma.theme.LemmaTheme

/** The colors of a settings row, which stays on `surface` while selected or disabled. */
@Composable
internal fun settingsRowColors(): ListItemColors =
    ListItemDefaults.segmentedColors(
        containerColor = LemmaTheme.colors.surface,
        disabledContainerColor = LemmaTheme.colors.surface,
        selectedContainerColor = LemmaTheme.colors.surface,
    )
