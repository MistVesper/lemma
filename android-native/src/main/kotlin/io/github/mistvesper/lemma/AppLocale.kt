package io.github.mistvesper.lemma

import android.content.res.Configuration
import android.content.res.Resources
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import java.util.Locale

/**
 * Shows [content] in the language of [tag], or of the system when null. Dialogs and popups reset
 * [LocalContext] and [LocalConfiguration] but inherit [LocalResources], which strings come from.
 */
@Composable
internal fun AppLocale(tag: String?, content: @Composable () -> Unit) {
    val locale = tag?.let(Locale::forLanguageTag) ?: Resources.getSystem().configuration.locales[0]
    Locale.setDefault(locale)
    val context = LocalContext.current
    val configuration = LocalConfiguration.current
    val localizedConfiguration =
        remember(configuration, locale) {
            Configuration(configuration).apply { setLocale(locale) }
        }
    val localizedContext =
        remember(context, localizedConfiguration) {
            context.createConfigurationContext(localizedConfiguration)
        }
    CompositionLocalProvider(
        LocalConfiguration provides localizedConfiguration,
        LocalContext provides localizedContext,
        LocalResources provides localizedContext.resources,
        content = content,
    )
}
