package io.github.mistvesper.lemma.ui.provider

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ModelCapabilityBadge
import io.github.mistvesper.lemma.i18n.UiText
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.theme.rowTitle
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSwitch
import io.github.mistvesper.lemma.ui.components.ModelBrandIcon
import io.github.mistvesper.lemma.ui.components.brandFallback
import io.github.mistvesper.lemma.ui.components.formatContextWindow
import io.github.mistvesper.lemma.ui.components.rememberModelBrand
import io.github.mistvesper.lemma.ui.components.settingsCard
import io.github.mistvesper.lemma.uniffi.modelCapabilityBadges

/**
 * Models with brand icon, name, differing ID, capability badges, formatted context window, per-row
 * validation notices, edit and remove buttons, and enabled switch.
 */
@Composable
internal fun ModelRows(
    models: List<Model>,
    apiFormat: ApiFormat,
    baseUrl: String,
    violationsById: Map<String, List<UiText>>,
    onEdit: (String) -> Unit,
    onEnabledChange: (String, Boolean) -> Unit,
    onRemove: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth().settingsCard()) {
        models.forEachIndexed { index, model ->
            if (index > 0) {
                HorizontalDivider(
                    color = LemmaTheme.colors.border,
                    modifier = Modifier.padding(start = 16.dp),
                )
            }
            ModelRow(
                model = model,
                apiFormat = apiFormat,
                baseUrl = baseUrl,
                violations = violationsById[model.id].orEmpty(),
                onEdit = { onEdit(model.id) },
                onEnabledChange = { onEnabledChange(model.id, it) },
                onRemove = { onRemove(model.id) },
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ModelRow(
    model: Model,
    apiFormat: ApiFormat,
    baseUrl: String,
    violations: List<UiText>,
    onEdit: () -> Unit,
    onEnabledChange: (Boolean) -> Unit,
    onRemove: () -> Unit,
) {
    val switchLabel = stringResource(R.string.provider_enable_named, model.id)
    val contextWindowLabel = stringResource(R.string.provider_context_window)
    val badges =
        remember(apiFormat, model.capabilities, model.params) {
            modelCapabilityBadges(apiFormat, model.capabilities, model.params)
        }
    Column(
        modifier =
            Modifier.fillMaxWidth().padding(start = 16.dp, end = 12.dp, top = 4.dp, bottom = 4.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().heightIn(min = 56.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ModelBrandIcon(
                brand = rememberModelBrand(model.vendor, model.id, baseUrl),
                fallback = brandFallback(model.id, model.name),
                size = 20.dp,
            )
            Spacer(modifier = Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f).padding(vertical = 8.dp)) {
                Text(
                    text = model.name,
                    style = LemmaTheme.typography.rowTitle,
                    color = LemmaTheme.colors.text,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (model.name != model.id) {
                    Text(
                        text = model.id,
                        style =
                            LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily),
                        color = LemmaTheme.colors.textTertiary,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (badges.isNotEmpty() || model.contextWindow != null) {
                    Spacer(modifier = Modifier.height(4.dp))
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                        itemVerticalAlignment = Alignment.CenterVertically,
                    ) {
                        badges.forEach { badge ->
                            Icon(
                                painter = painterResource(badgeIcon(badge)),
                                contentDescription = stringResource(badgeLabel(badge)),
                                tint = LemmaTheme.colors.textTertiary,
                                modifier = Modifier.size(14.dp),
                            )
                        }
                        model.contextWindow?.let { tokens ->
                            Text(
                                text = formatContextWindow(tokens),
                                style = LemmaTheme.typography.caption,
                                color = LemmaTheme.colors.textTertiary,
                                modifier =
                                    Modifier.semantics { contentDescription = contextWindowLabel },
                            )
                        }
                    }
                }
            }
            LemmaIconButton(
                icon = R.drawable.icon_pencil,
                contentDescription = stringResource(R.string.provider_edit_model),
                onClick = onEdit,
                tint = LemmaTheme.colors.textSecondary,
            )
            LemmaIconButton(
                icon = R.drawable.icon_trash_2,
                contentDescription = stringResource(R.string.provider_remove_model),
                onClick = onRemove,
                tint = LemmaTheme.colors.textSecondary,
            )
            LemmaSwitch(
                checked = model.enabled,
                onCheckedChange = onEnabledChange,
                modifier = Modifier.semantics { contentDescription = switchLabel },
            )
        }
        violations.forEach { violation ->
            Text(
                text = violation.text(),
                style = LemmaTheme.typography.small,
                color = LemmaTheme.colors.danger,
                modifier = Modifier.padding(start = 30.dp, bottom = 6.dp),
            )
        }
    }
}

@DrawableRes
private fun badgeIcon(badge: ModelCapabilityBadge): Int =
    when (badge) {
        ModelCapabilityBadge.IMAGE -> R.drawable.icon_eye
        ModelCapabilityBadge.AUDIO -> R.drawable.icon_mic
        ModelCapabilityBadge.VIDEO -> R.drawable.icon_clapperboard
        ModelCapabilityBadge.FILE -> R.drawable.icon_file_text
        ModelCapabilityBadge.TOOLS -> R.drawable.icon_hammer
        ModelCapabilityBadge.REASONING -> R.drawable.icon_lightbulb
        ModelCapabilityBadge.WEB -> R.drawable.icon_globe
    }

@StringRes
private fun badgeLabel(badge: ModelCapabilityBadge): Int =
    when (badge) {
        ModelCapabilityBadge.IMAGE -> R.string.model_feature_image_input_label
        ModelCapabilityBadge.AUDIO -> R.string.model_feature_audio_input_label
        ModelCapabilityBadge.VIDEO -> R.string.model_feature_video_input_label
        ModelCapabilityBadge.FILE -> R.string.model_feature_file_input_label
        ModelCapabilityBadge.TOOLS -> R.string.model_feature_tools_label
        ModelCapabilityBadge.REASONING -> R.string.provider_capability_reasoning
        ModelCapabilityBadge.WEB -> R.string.provider_capability_web
    }
