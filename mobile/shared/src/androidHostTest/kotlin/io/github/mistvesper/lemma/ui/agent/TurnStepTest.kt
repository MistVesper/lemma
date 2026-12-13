package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.client.MessageStatus
import kotlin.test.Test
import kotlin.test.assertEquals

class TurnStepTest {

    private fun assistant(
        id: String,
        status: MessageStatus = MessageStatus.Done,
        blocks: List<UiBlock> = emptyList(),
    ) = UiMessage(id, MessageRole.Assistant, blocks = blocks, status = status)

    private fun call(
        id: String,
        name: String = "bash",
        isError: Boolean = false,
        running: Boolean = false,
    ) = UiToolCall(id, name, "{}", running, output = "out", isError = isError)

    @Test
    fun toolArgumentsShowTheirPathCommandQueryOrUrl() {
        assertEquals(
            listOf(
                "src/app.ts",
                "notes.txt",
                "git status",
                "lemma architecture",
                "https://example.com",
                """{"x":1}""",
                """{"path":""}""",
                """{"command":42}""",
                "not-json",
                "[1,2]",
            ),
            listOf(
                    "read_file" to """{"path":"src/app.ts"}""",
                    "write_file" to """{"path":"notes.txt","content":"hi"}""",
                    "bash" to """{"command":"git status"}""",
                    "web_search" to """{"query":"lemma architecture"}""",
                    "web_fetch" to """{"url":"https://example.com"}""",
                    "custom_tool" to """{"x":1}""",
                    "read_file" to """{"path":""}""",
                    "bash" to """{"command":42}""",
                    "read_file" to "not-json",
                    "read_file" to "[1,2]",
                )
                .map { (name, arguments) -> formatToolArgument(name, arguments) },
        )
    }

    @Test
    fun thinkingBecomesAProseStepNamedByItsFirstLine() {
        val steps =
            buildTurnSteps(
                listOf(
                    assistant(
                        "a1",
                        status = MessageStatus.Streaming,
                        blocks =
                            listOf(
                                UiBlock.Thinking("\n  First line\nSecond line", startedAt = 1_000)
                            ),
                    ),
                    assistant("a2", blocks = listOf(UiBlock.Thinking("   \n  ", 1_000, 2_000))),
                    assistant(
                        "a3",
                        status = MessageStatus.Streaming,
                        blocks = listOf(UiBlock.Thinking("", startedAt = 3_000)),
                    ),
                    assistant(
                        "a4",
                        status = MessageStatus.Streaming,
                        blocks = listOf(UiBlock.Thinking(""), UiBlock.Text("ignored")),
                    ),
                )
            )

        assertEquals(
            listOf(
                TurnStep(
                    "a1:thinking:0",
                    null,
                    "First line",
                    1_000,
                    null,
                    true,
                    StepDetail.Prose("\n  First line\nSecond line"),
                ),
                TurnStep(
                    "a2:thinking:0",
                    null,
                    "",
                    1_000,
                    2_000,
                    false,
                    StepDetail.Prose("   \n  "),
                ),
                TurnStep("a3:thinking:0", null, "", 3_000, null, true, StepDetail.Prose("")),
            ),
            steps,
        )
        assertEquals(true, steps.first().plainArgument)
    }

    @Test
    fun stepsPreserveInterleavedThinkingAndToolCallOrderWithinAndAcrossMessages() {
        val steps =
            buildTurnSteps(
                listOf(
                    assistant(
                        "a1",
                        blocks =
                            listOf(
                                UiBlock.Thinking("Plan 1", 100, 200),
                                call("c1"),
                                UiBlock.Text("Intermediate"),
                                UiBlock.Thinking("Plan 2", 300, 400),
                                call("c2", "read_file"),
                            ),
                    ),
                    assistant(
                        "a2",
                        status = MessageStatus.Streaming,
                        blocks =
                            listOf(
                                UiBlock.Thinking("More", startedAt = 500),
                                call("c3", "web_search", running = true),
                            ),
                    ),
                )
            )

        assertEquals(
            listOf("a1:thinking:0", "c1", "a1:thinking:1", "c2", "a2:thinking:0", "c3"),
            steps.map { it.id },
        )
        assertEquals(listOf(true, false, true, false, true, true), steps.map { it.plainArgument })
        assertEquals(StepDetail.Output("out"), steps[1].detail)
        assertEquals(emptyList<TurnStep>(), buildTurnSteps(emptyList()))
    }

    @Test
    fun aFailedCallIsSelfHealedOnlyWhenALaterCallSucceedsOrALaterStepSettles() {
        fun healed(vararg messages: UiMessage) =
            buildTurnSteps(messages.toList()).map { it.isError to it.selfHealed }

        assertEquals(
            listOf(true to true, false to false),
            healed(assistant("a1", blocks = listOf(call("c1", isError = true), call("c2")))),
        )
        assertEquals(
            listOf(true to true),
            healed(
                assistant("a1", blocks = listOf(call("c1", isError = true))),
                assistant("a2"),
            ),
        )
        assertEquals(
            listOf(true to false),
            healed(
                assistant("a1", blocks = listOf(call("c1", isError = true))),
                assistant("a2", status = MessageStatus.Error),
            ),
        )
        assertEquals(
            listOf(true to false, false to false),
            healed(
                assistant(
                    "a1",
                    status = MessageStatus.Streaming,
                    blocks = listOf(call("c1", isError = true), call("c2", running = true)),
                )
            ),
        )
    }
}
