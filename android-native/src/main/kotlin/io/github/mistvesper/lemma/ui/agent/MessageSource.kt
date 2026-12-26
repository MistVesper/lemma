package io.github.mistvesper.lemma.ui.agent

import androidx.compose.runtime.Immutable

/** The [model] that wrote a reply and the name of its [provider], when that is known. */
@Immutable internal data class MessageSource(val model: String, val provider: String?)
