package io.github.mistvesper.lemma.i18n

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource

/** Text a view model hands the UI, resolved against the current locale where it is shown. */
sealed interface UiText {

    @Composable fun text(): String

    /** A string resource formatted with [args], each [UiText] arg resolved first. */
    data class Resource(@StringRes val id: Int, val args: List<Any> = emptyList()) : UiText {
        @Suppress("SpreadOperator")
        @Composable
        override fun text(): String =
            stringResource(
                id,
                *args.map { if (it is UiText) it.text() else it }.toTypedArray(),
            )
    }

    /** Text shown as received, such as an upstream failure message. */
    data class Raw(val text: String) : UiText {
        @Composable override fun text(): String = text
    }

    /** One line per entry of [lines]. */
    data class Lines(val lines: List<UiText>) : UiText {
        @Composable override fun text(): String = lines.map { it.text() }.joinToString("\n")
    }
}
