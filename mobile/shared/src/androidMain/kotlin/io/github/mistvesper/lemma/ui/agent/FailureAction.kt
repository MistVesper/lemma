package io.github.mistvesper.lemma.ui.agent

/** What a user can do about a failed reply, in the order the failure card offers them. */
internal enum class FailureAction {
    Retry,
    SwitchModel,
    OpenProviderSettings,
    NewSession,
}
