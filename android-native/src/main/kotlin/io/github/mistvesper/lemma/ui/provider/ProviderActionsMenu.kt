package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.layout.Box
import androidx.compose.material3.HorizontalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.Provider
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenu
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenuItem
import io.github.mistvesper.lemma.ui.components.LemmaIconButton

/** The overflow button of a provider page with the actions [provider] allows. */
@Composable
internal fun ProviderActionsMenu(
    provider: Provider,
    onRename: () -> Unit,
    onAddFormat: () -> Unit,
    onRemove: (ProviderRemoval) -> Unit,
    modifier: Modifier = Modifier,
) {
    var open by remember { mutableStateOf(false) }
    val pick: (() -> Unit) -> Unit = { action ->
        open = false
        action()
    }

    Box(modifier = modifier) {
        LemmaIconButton(
            icon = R.drawable.icon_ellipsis_vertical,
            contentDescription = stringResource(R.string.session_actions),
            onClick = { open = true },
        )
        LemmaDropdownMenu(expanded = open, onDismiss = { open = false }) {
            LemmaDropdownMenuItem(
                title = stringResource(R.string.provider_rename),
                icon = R.drawable.icon_pencil,
                onClick = { pick(onRename) },
            )
            if (provider.missingFormats.isNotEmpty()) {
                LemmaDropdownMenuItem(
                    title = stringResource(R.string.provider_add_format),
                    icon = R.drawable.icon_plus,
                    onClick = { pick(onAddFormat) },
                )
            }
            if (!provider.builtin || provider.resettable) {
                HorizontalDivider(color = LemmaTheme.colors.border)
            }
            if (provider.builtin && provider.resettable) {
                LemmaDropdownMenuItem(
                    title = stringResource(R.string.provider_reset_preset),
                    icon = R.drawable.icon_rotate_ccw,
                    destructive = true,
                    onClick = { pick { onRemove(ProviderRemoval.Reset) } },
                )
            }
            if (!provider.builtin && provider.endpoints.size > 1) {
                LemmaDropdownMenuItem(
                    title = stringResource(R.string.provider_remove_format),
                    icon = R.drawable.icon_trash_2,
                    destructive = true,
                    onClick = { pick { onRemove(ProviderRemoval.Format) } },
                )
            }
            if (!provider.builtin) {
                LemmaDropdownMenuItem(
                    title = stringResource(R.string.provider_delete_provider),
                    icon = R.drawable.icon_trash_2,
                    destructive = true,
                    onClick = { pick { onRemove(ProviderRemoval.Provider) } },
                )
            }
        }
    }
}
