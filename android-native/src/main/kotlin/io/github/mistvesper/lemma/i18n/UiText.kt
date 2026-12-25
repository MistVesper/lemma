package io.github.mistvesper.lemma.i18n

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource

/** A Latin letter or digit that a Chinese character follows without a space. */
private val LATIN_BEFORE_HAN = Regex("""[A-Za-z0-9](?=\p{script=Han})""")

/** Text a view model hands the UI, resolved against the current locale where it is shown. */
sealed interface UiText {

    @Composable fun text(): String

    /**
     * A string resource formatted with [args], each [UiText] arg resolved first and set apart by a
     * space when it ends in a Latin letter or digit before a Chinese character.
     */
    data class Resource(@StringRes val id: Int, val args: List<Any> = emptyList()) : UiText {
        @Suppress("SpreadOperator")
        @Composable
        override fun text(): String {
            val text =
                stringResource(
                    id,
                    *args.map { if (it is UiText) it.text() else it }.toTypedArray(),
                )
            return if (args.any { it is UiText }) text.replace(LATIN_BEFORE_HAN, "$0 ") else text
        }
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
