package io.github.mistvesper.lemma.ui.agent

private val HEADING = Regex("""^\s*#{1,6}\s+""")
private val EMPHASIS = Regex("""^(\*{1,3})(?=[^\s*/.])(.*?)(?<=\S)\1""")
private val CUT_EMPHASIS = Regex("""^\*{2,3}(?=[^\s*/.])""")

/**
 * The tree title [raw] without the Markdown heading or emphasis marks it starts with, so the row
 * begins with a word; emphasis the preview cut short loses its opening marks alone.
 */
internal fun plainTreeTitle(raw: String): String =
    raw.replaceFirst(HEADING, "").replaceFirst(EMPHASIS, "$2").replaceFirst(CUT_EMPHASIS, "")
