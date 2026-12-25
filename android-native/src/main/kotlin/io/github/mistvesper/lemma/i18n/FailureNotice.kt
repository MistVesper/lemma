package io.github.mistvesper.lemma.i18n

/** A failure to show: its localized [text] and the raw [detail] a copy action offers. */
data class FailureNotice(val text: UiText, val detail: String)
