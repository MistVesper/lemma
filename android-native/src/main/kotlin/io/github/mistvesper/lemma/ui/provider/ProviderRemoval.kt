package io.github.mistvesper.lemma.ui.provider

/** A change of a provider that deletes API keys and asks first. */
internal enum class ProviderRemoval {
    Reset,
    Format,
    Provider,
}
