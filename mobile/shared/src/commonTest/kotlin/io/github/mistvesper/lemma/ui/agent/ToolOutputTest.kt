package io.github.mistvesper.lemma.ui.agent

import kotlin.test.Test
import kotlin.test.assertEquals

class ToolOutputTest {

    private fun call(
        name: String,
        output: String,
        details: String = "",
        arguments: String = "{}",
    ) = UiToolCall("c1", name, arguments, running = false, output = output, details = details)

    private fun output(text: String, via: String? = null) = ToolOutput(StepDetail.Output(text), via)

    @Test
    fun pathsEndInTheirLastNonEmptySegment() {
        assertEquals(
            listOf("main.rs", "bin", "plain", "/"),
            listOf("C:\\work\\project\\main.rs", "/usr/local/bin/", "plain", "/")
                .map(::lastPathSegment),
        )
    }

    @Test
    fun failedAndRunningCallsShowTheirLiveOrErrorOutput() {
        val failed =
            UiToolCall(
                id = "c1",
                name = "read_file",
                arguments = "{}",
                running = false,
                output = "not found",
                details = """{"path":"src/lib.rs"}""",
                isError = true,
            )
        val streaming = UiToolCall("c1", "bash", "{}", running = true, output = "chunk 1\nchunk 2")
        assertEquals(output("not found"), parseToolOutput(failed, "src/lib.rs"))
        assertEquals(output("chunk 1\nchunk 2"), parseToolOutput(streaming, "cargo test"))
    }

    @Test
    fun readFilesShowRawFileContentInTheLanguageOfTheirExtension() {
        fun read(path: String, content: String) =
            parseToolOutput(call("read_file", content, details = """{"path":"$path"}"""), path)
                .detail

        assertEquals(
            listOf(
                StepDetail.Code("const x = 1;\nconst y = 2;", "ts"),
                StepDetail.Code("\"literal json string\"", "json"),
                StepDetail.Code("fn main() {}", "rust"),
                StepDetail.Code("all:", null),
                StepDetail.Code("[core]", null),
            ),
            listOf(
                read("src/main.ts", "const x = 1;\nconst y = 2;"),
                read("data/str.json", "\"literal json string\""),
                read("src/LIB.RS", "fn main() {}"),
                read("Makefile", "all:"),
                read(".gitconfig", "[core]"),
            ),
        )
    }

    @Test
    fun writtenFilesShowTheContentTheyWroteOrTheRawOutput() {
        assertEquals(
            listOf(
                StepDetail.Code("# Hello", "markdown"),
                StepDetail.Output("wrote 3 bytes to a.txt"),
                StepDetail.Output("ok"),
            ),
            listOf(
                    """{"path":"README.md","content":"# Hello"}""" to "wrote 7 bytes to README.md",
                    """{"path":"a.txt"}""" to "wrote 3 bytes to a.txt",
                    "bad-json" to "ok",
                )
                .map { (arguments, out) ->
                    parseToolOutput(call("write_file", out, arguments = arguments), "README.md")
                        .detail
                },
        )
    }

    @Test
    fun commandsFormatStructuredDetailsOrFallBackToOutput() {
        fun bash(details: String, out: String = "fallback") =
            (parseToolOutput(call("bash", out, details = details), "ls").detail
                    as StepDetail.Output)
                .text

        assertEquals(
            listOf("file.txt\nwarn\n[timeout]", "exit 2", "", "", "", "plain text", "out"),
            listOf(
                bash("""{"exit_code":0,"stdout":"file.txt","stderr":"warn","stopped":"timeout"}"""),
                bash("""{"exit_code":2,"stdout":"","stderr":""}"""),
                bash("""{"exit_code":0}"""),
                bash("""{"exit_code":"2"}"""),
                bash("""{"stopped":""}"""),
                bash("", out = "plain text"),
                bash("""{"stdout":"out","exit_code":1}"""),
            ),
        )
    }

    @Test
    fun webSearchesListStructuredDetailHitsWithBackendOrFallBackToOutput() {
        val details =
            """
            {"provider":"exa","note":"Top hits","results":[
              "skip-non-object", null,
              {"title":"Rust","url":"https://rust-lang.org","snippet":"Systems language"},
              {"url":"https://doc.rust-lang.org","summary":"Docs summary"},
              {"text":"Fallback text"},
              {}
            ]}
            """
                .trimIndent()

        assertEquals(
            ToolOutput(
                StepDetail.Web(
                    "Top hits",
                    listOf(
                        StepDetail.Web.Hit("Rust", "https://rust-lang.org", "Systems language"),
                        StepDetail.Web.Hit(
                            "https://doc.rust-lang.org",
                            "https://doc.rust-lang.org",
                            "Docs summary",
                        ),
                        StepDetail.Web.Hit("", "", "Fallback text"),
                        StepDetail.Web.Hit("", "", ""),
                    ),
                ),
                via = "exa",
            ),
            parseToolOutput(call("web_search", "model text", details = details), "rust"),
        )
        assertEquals(
            ToolOutput(StepDetail.Web(null, emptyList())),
            parseToolOutput(call("web_search", "none", details = """{"results":[]}"""), "rust"),
        )
        assertEquals(
            output("plain fallback"),
            parseToolOutput(call("web_search", "plain fallback", details = ""), "bad"),
        )
        assertEquals(
            output("plain fallback"),
            parseToolOutput(
                call("web_search", "plain fallback", details = """{"results":"none"}"""),
                "bad",
            ),
        )
    }

    @Test
    fun fetchedPagesShowStructuredDetailTitleAndContentWithBackendOrFallBackToOutput() {
        fun fetch(details: String, out: String = "raw fetch") =
            parseToolOutput(call("web_fetch", out, details = details), "https://a.com")

        assertEquals(
            listOf(
                output("Title\n\nBody", via = "deepseek"),
                output("Only text"),
                output("Only title"),
                output(""),
                output("raw fetch"),
                output("raw fetch"),
            ),
            listOf(
                fetch("""{"provider":"deepseek","title":"Title","content":"Body"}"""),
                fetch("""{"content":"","text":"Only text"}"""),
                fetch("""{"title":"Only title"}"""),
                fetch("""{"text":""}"""),
                fetch("{}"),
                fetch(""),
            ),
        )
    }

    @Test
    fun otherToolsShowTheirRawOutput() {
        assertEquals(output("done"), parseToolOutput(call("custom_tool", "done"), ""))
    }
}
