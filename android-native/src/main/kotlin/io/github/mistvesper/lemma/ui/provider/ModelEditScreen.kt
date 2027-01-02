package io.github.mistvesper.lemma.ui.provider

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.core.ApiFormat
import io.github.mistvesper.lemma.core.CapabilityCatalogItem
import io.github.mistvesper.lemma.core.Model
import io.github.mistvesper.lemma.core.ParamCatalogItem
import io.github.mistvesper.lemma.surface.ResolvedVendor
import io.github.mistvesper.lemma.theme.LemmaMonoFontFamily
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaButton
import io.github.mistvesper.lemma.ui.components.LemmaButtonVariant
import io.github.mistvesper.lemma.ui.components.LemmaIconButton
import io.github.mistvesper.lemma.ui.components.LemmaSwitch
import io.github.mistvesper.lemma.ui.components.ModelBrandIcon
import io.github.mistvesper.lemma.ui.components.brand
import io.github.mistvesper.lemma.ui.components.brandFallback
import io.github.mistvesper.lemma.ui.components.known
import io.github.mistvesper.lemma.uniffi.resolveModelVendor

/** The sheet over the model editor. */
private sealed interface ModelEditorSheet {
    data object Closed : ModelEditorSheet

    data object Library : ModelEditorSheet

    /** The details of the parameter [key], which stays mounted while they show. */
    data class Detail(val key: String) : ModelEditorSheet
}

/**
 * Full-screen editor for one [model] of the endpoint at [baseUrl] under [apiFormat]: its metadata
 * and capabilities in one tab, and the parameters its requests carry in the other. Leaving through
 * [onCancel] drops the changes.
 */
@Composable
internal fun ModelEditScreen(
    model: Model,
    apiFormat: ApiFormat,
    baseUrl: String,
    capabilityCatalog: List<CapabilityCatalogItem>,
    paramCatalog: List<ParamCatalogItem>,
    onSave: (Model) -> Unit,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var draft by remember(model.id) { mutableStateOf(model) }
    var tab by remember(model.id) { mutableStateOf(ModelEditorTab.Model) }
    var sheet by remember(model.id) { mutableStateOf<ModelEditorSheet>(ModelEditorSheet.Closed) }
    val name = draft.name.trim().ifEmpty { draft.id }
    var revealedKey by remember(model.id) { mutableStateOf<String?>(null) }
    val focusManager = LocalFocusManager.current
    val vendor =
        remember(draft.vendor, draft.id, baseUrl) {
            resolveModelVendor(draft.vendor, draft.id, baseUrl)
        }
    val capabilities =
        remember(draft, apiFormat, capabilityCatalog) {
            capabilityEntries(draft, apiFormat, capabilityCatalog)
        }
    val parameters =
        remember(draft, apiFormat, capabilityCatalog, paramCatalog) {
            parameterEntries(draft, apiFormat, capabilityCatalog, paramCatalog)
        }
    val mounted = remember(parameters) { parameters.filter { it.mounted } }

    Column(
        modifier =
            modifier
                .fillMaxSize()
                .background(LemmaTheme.colors.canvas)
                .safeDrawingPadding()
                .imePadding()
    ) {
        ModelEditorTopBar(name = name, id = draft.id, onBack = onCancel) {
            ModelBrandIcon(
                brand = vendor?.known?.brand,
                fallback = brandFallback(draft.id, draft.name),
                size = 24.dp,
            )
        }
        ModelEditorTabs(
            selected = tab,
            parameterCount = mounted.size,
            onSelect = { tab = it },
            modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 8.dp),
        )
        when (tab) {
            ModelEditorTab.Model ->
                Column(modifier = Modifier.weight(1f).verticalScroll(rememberScrollState())) {
                    ModelBasicFields(
                        model = draft,
                        baseUrl = baseUrl,
                        onChange = { draft = it },
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                    )
                    CapabilityRows(
                        capabilities = capabilities,
                        currentVendor = vendor,
                        onToggle = { key, enabled ->
                            draft = modelWithCapability(draft, apiFormat, key, enabled)
                        },
                    )
                }
            ModelEditorTab.Parameters ->
                ParameterRows(
                    parameters = mounted,
                    currentVendor = vendor,
                    revealedKey = revealedKey.takeIf { sheet == ModelEditorSheet.Closed },
                    onReveal = { revealedKey = null },
                    onOpen = { sheet = ModelEditorSheet.Detail(it) },
                    modifier = Modifier.weight(1f),
                )
        }
        HorizontalDivider(color = LemmaTheme.colors.border)
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (tab == ModelEditorTab.Parameters) {
                LemmaButton(
                    text = stringResource(R.string.provider_add_param),
                    onClick = { sheet = ModelEditorSheet.Library },
                    modifier = Modifier.weight(1f),
                    variant = LemmaButtonVariant.Secondary,
                    icon = R.drawable.icon_plus,
                )
            }
            LemmaButton(
                text = stringResource(R.string.common_save),
                onClick = {
                    focusManager.clearFocus()
                    onSave(draft.copy(name = draft.name.trim().ifEmpty { draft.id }))
                },
                modifier = Modifier.weight(1f),
            )
        }
    }
    when (val open = sheet) {
        ModelEditorSheet.Closed -> Unit
        ModelEditorSheet.Library ->
            ParamLibrarySheet(
                parameters = parameters,
                currentVendor = vendor,
                onAdd = {
                    draft = modelWithMounted(draft, apiFormat, it, mounted = true)
                    revealedKey = it.meta.key
                },
                onOpen = {
                    sheet = ModelEditorSheet.Detail(it)
                    revealedKey = it
                },
                onDismiss = { sheet = ModelEditorSheet.Closed },
            )
        is ModelEditorSheet.Detail ->
            mounted
                .find { it.meta.key == open.key }
                ?.let { entry ->
                    ParamDetailSheet(
                        entry = entry,
                        currentVendor = vendor,
                        onChange = { spec ->
                            if (draft.params.any { it.key == spec.key }) {
                                draft = modelWithParam(draft, apiFormat, spec.key, spec)
                            }
                        },
                        onRemove = {
                            sheet = ModelEditorSheet.Closed
                            draft = modelWithMounted(draft, apiFormat, entry, mounted = false)
                        },
                        onDismiss = { sheet = ModelEditorSheet.Closed },
                    )
                }
    }
}

@Composable
private fun ModelEditorTopBar(
    name: String,
    id: String,
    onBack: () -> Unit,
    icon: @Composable () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(start = 4.dp, end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        LemmaIconButton(
            icon = R.drawable.icon_arrow_left,
            contentDescription = stringResource(R.string.common_back),
            onClick = onBack,
        )
        Spacer(modifier = Modifier.width(4.dp))
        icon()
        Spacer(modifier = Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = name,
                style = LemmaTheme.typography.title,
                color = LemmaTheme.colors.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { heading() },
            )
            Text(
                text = id,
                style = LemmaTheme.typography.caption.copy(fontFamily = LemmaMonoFontFamily),
                color = LemmaTheme.colors.textSecondary,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun CapabilityRows(
    capabilities: List<CapabilityEntry>,
    currentVendor: ResolvedVendor?,
    onToggle: (String, Boolean) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 16.dp)) {
        Text(
            text = stringResource(R.string.provider_capabilities),
            style = LemmaTheme.typography.body.copy(fontWeight = FontWeight.SemiBold),
            color = LemmaTheme.colors.textSecondary,
            modifier =
                Modifier.padding(horizontal = 16.dp, vertical = 4.dp).semantics { heading() },
        )
        capabilities.forEach { entry ->
            Row(
                modifier =
                    Modifier.fillMaxWidth()
                        .heightIn(min = 68.dp)
                        .toggleable(
                            value = entry.enabled,
                            role = Role.Switch,
                            onValueChange = { onToggle(entry.meta.key, it) },
                        )
                        .padding(horizontal = 16.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    FeatureHeading(meta = entry.meta, currentVendor = currentVendor)
                    WirePath(path = entry.meta.wire)
                }
                LemmaSwitch(checked = entry.enabled, onCheckedChange = null)
            }
        }
    }
}
