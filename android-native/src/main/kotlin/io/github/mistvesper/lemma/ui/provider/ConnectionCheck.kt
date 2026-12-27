package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.FailureNoticeText
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenu
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenuItem
import io.github.mistvesper.lemma.ui.components.LemmaField
import io.github.mistvesper.lemma.ui.components.controlSurface

/**
 * The connectivity check: a choice among [models] and the check action, which [enabled] gates
 * besides an empty model list and a running check, with the failure of the last check below it.
 */
@Composable
internal fun ConnectionCheck(
    models: List<String>,
    model: String?,
    result: CheckResult?,
    enabled: Boolean,
    onPickModel: (String) -> Unit,
    onCheck: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var picking by remember { mutableStateOf(false) }
    val interactionSource = remember { MutableInteractionSource() }
    Column(modifier = modifier) {
        LemmaField(
            label = stringResource(R.string.provider_check),
            description =
                stringResource(
                    if (result == CheckResult.Passed) R.string.provider_check_passed
                    else R.string.provider_check_desc
                ),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Box(modifier = Modifier.weight(1f)) {
                    Row(
                        modifier =
                            Modifier.fillMaxWidth()
                                .heightIn(min = 48.dp)
                                .controlSurface(interactionSource, LemmaTheme.shapes.lg)
                                .clickable(
                                    interactionSource = interactionSource,
                                    indication = LocalIndication.current,
                                    enabled = models.isNotEmpty(),
                                    role = Role.DropdownList,
                                ) {
                                    picking = true
                                }
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = model ?: stringResource(R.string.provider_check_no_models),
                            style = LemmaTheme.typography.body,
                            color =
                                if (model == null) LemmaTheme.colors.textTertiary
                                else LemmaTheme.colors.text,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        Icon(
                            painter = painterResource(R.drawable.icon_chevron_down),
                            contentDescription = null,
                            tint = LemmaTheme.colors.textTertiary,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    LemmaDropdownMenu(expanded = picking, onDismiss = { picking = false }) {
                        models.forEach { option ->
                            LemmaDropdownMenuItem(
                                title = option,
                                onClick = {
                                    picking = false
                                    onPickModel(option)
                                },
                            )
                        }
                    }
                }
                LemmaButton(
                    text = stringResource(R.string.provider_check_action),
                    onClick = onCheck,
                    variant = LemmaButtonVariant.Secondary,
                    enabled = enabled && model != null && result != CheckResult.Checking,
                    icon =
                        when (result) {
                            CheckResult.Passed -> R.drawable.icon_check
                            is CheckResult.Failed -> R.drawable.icon_x
                            CheckResult.Checking,
                            null -> null
                        },
                )
            }
        }
        FailureNoticeText((result as? CheckResult.Failed)?.notice)
    }
}
