package io.github.mistvesper.lemma.ui.agent

/** The last component of the absolute [path], or the whole path of a file system root. */
internal fun directoryName(path: String): String = path.substringAfterLast('/').ifEmpty { path }
