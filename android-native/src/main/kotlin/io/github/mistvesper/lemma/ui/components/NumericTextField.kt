package io.github.mistvesper.lemma.ui.components

import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType

/**
 * An input for a whole number between the optional [min] and [max]. Typing leaves the text alone;
 * once the focus leaves, on Done, or when the field goes away, [onCommit] receives the clamped
 * number, or null for an empty field. The field then shows [value] again.
 */
@Composable
internal fun IntegerTextField(
    value: Long?,
    min: Long?,
    max: Long?,
    onCommit: (Long?) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    trailingContent: (@Composable () -> Unit)? = null,
) {
    NumericTextField(
        text = value?.toString().orEmpty(),
        filter = { numericCharacters(it, signed = min == null || min < 0, decimal = false) },
        onCommit = { draft -> commitDraft(draft, String::toLongOrNull, min, max, onCommit) },
        keyboardType = KeyboardType.Number,
        placeholder = placeholder,
        trailingContent = trailingContent,
        modifier = modifier,
    )
}

/** [IntegerTextField] for a decimal number. */
@Composable
internal fun DecimalTextField(
    value: Double?,
    min: Double?,
    max: Double?,
    onCommit: (Double?) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
) {
    NumericTextField(
        text = value?.toString().orEmpty(),
        filter = { numericCharacters(it, signed = min == null || min < 0, decimal = true) },
        onCommit = { draft -> commitDraft(draft, String::toDoubleOrNull, min, max, onCommit) },
        keyboardType = KeyboardType.Decimal,
        placeholder = placeholder,
        trailingContent = null,
        modifier = modifier,
    )
}

@Composable
private fun NumericTextField(
    text: String,
    filter: (String) -> String,
    onCommit: (String) -> Unit,
    keyboardType: KeyboardType,
    placeholder: String,
    trailingContent: (@Composable () -> Unit)?,
    modifier: Modifier = Modifier,
) {
    var draft by remember { mutableStateOf<String?>(null) }
    val currentOnCommit by rememberUpdatedState(onCommit)
    val commit = {
        draft?.let {
            draft = null
            currentOnCommit(it)
        }
        Unit
    }
    DisposableEffect(Unit) { onDispose(commit) }
    LemmaTextField(
        value = draft ?: text,
        onValueChange = { draft = filter(it) },
        placeholder = placeholder,
        keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
        onDone = commit,
        trailingContent = trailingContent,
        modifier = modifier.commitOnFocusLeave(commit),
    )
}

/** Passes the number in [draft] to [onCommit], or null when it is empty; other text is dropped. */
private fun <T : Comparable<T>> commitDraft(
    draft: String,
    parse: (String) -> T?,
    min: T?,
    max: T?,
    onCommit: (T?) -> Unit,
) {
    if (draft.isEmpty()) {
        onCommit(null)
        return
    }
    val number = parse(draft) ?: return
    onCommit(
        when {
            min != null && number < min -> min
            max != null && number > max -> max
            else -> number
        }
    )
}

/**
 * The characters of [raw] that form a number: digits, a leading minus when [signed], and the first
 * point when [decimal].
 */
internal fun numericCharacters(raw: String, signed: Boolean, decimal: Boolean): String =
    buildString {
        for (character in raw) {
            val accepted =
                when (character) {
                    in '0'..'9' -> true
                    '-' -> signed && isEmpty()
                    '.' -> decimal && '.' !in this
                    else -> false
                }
            if (accepted) append(character)
        }
    }
