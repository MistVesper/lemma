package io.github.mistvesper.lemma.ui.components

import android.app.UiModeManager
import android.os.Build
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import io.github.mistvesper.lemma.theme.LemmaTheme

/**
 * The outline of the control that [interactionSource] reports as focused while the user asks the
 * system for more contrast, else null.
 */
@Composable
internal fun highContrastFocusBorder(interactionSource: InteractionSource): BorderStroke? {
    val focused by interactionSource.collectIsFocusedAsState()
    return if (focused && isHighContrast()) BorderStroke(2.dp, LemmaTheme.colors.text) else null
}

/** Whether the contrast setting of Android 14 and later is above its default. */
@Composable
private fun isHighContrast(): Boolean {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return false
    val context = LocalContext.current
    val uiMode = remember(context) { context.getSystemService(UiModeManager::class.java) }
    var contrast by remember(uiMode) { mutableFloatStateOf(uiMode.contrast) }
    DisposableEffect(uiMode) {
        val listener = UiModeManager.ContrastChangeListener { contrast = it }
        uiMode.addContrastChangeListener(context.mainExecutor, listener)
        onDispose { uiMode.removeContrastChangeListener(listener) }
    }
    return contrast > 0f
}
