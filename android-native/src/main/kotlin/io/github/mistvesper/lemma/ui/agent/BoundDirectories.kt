package io.github.mistvesper.lemma.ui.agent

/** The directories a session's tools work in, once the engine has reported them. */
internal sealed interface BoundDirectories {
    data object Unknown : BoundDirectories

    /** The reported [paths], empty for a scratch directory. */
    data class Known(val paths: List<String>) : BoundDirectories
}

/** Whether a directory binding change was queued or refused before bindings were known. */
internal enum class DirectoryChangeResult {
    Queued,
    RejectedUnknown,
}
