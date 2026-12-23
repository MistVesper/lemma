package io.github.mistvesper.lemma.ui.agent

import io.github.mistvesper.lemma.core.ContentBlock
import io.github.mistvesper.lemma.core.Message
import io.github.mistvesper.lemma.core.MessageRole
import io.github.mistvesper.lemma.core.MessageStatus
import io.github.mistvesper.lemma.core.WebSearchBlock
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotSame
import kotlin.test.assertSame

class TurnStepTest {

    private val streaming = MessageStatus.DONE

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
                    stepOf(
                        "a1",
                        "q1",
                        thinkingOf("\n  First line\nSecond line", startedAt = 1_000),
                        status = streaming,
                    ),
                    stepOf("a2", "a1", thinkingOf("   \n  ", 1_000, 2_000)),
                    stepOf("a3", "a2", thinkingOf("", startedAt = 3_000), status = streaming),
                    stepOf("a4", "a3", thinkingOf("", 3_000, 4_000), status = streaming),
                    stepOf("a5", "a4", thinkingOf(""), textOf("ignored"), status = streaming),
                ),
                open = true,
            )

        assertEquals(
            listOf(
                TurnStep(
                    "a1:thinking:0",
                    null,
                    "First line",
                    1_000,
                    null,
                    false,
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
                TurnStep("a3:thinking:0", null, "", 3_000, null, false, StepDetail.Prose("")),
                TurnStep("a4:thinking:0", null, "", 3_000, 4_000, false, StepDetail.Prose("")),
            ),
            steps,
        )
        assertEquals(true, steps.first().plainArgument)
    }

    @Test
    fun aThinkingBlockRunsOnlyInTheOpenFinalStepUntilItsBlockCloses() {
        val openFinal =
            listOf(
                stepOf("a1", "q1", thinkingOf("Earlier", startedAt = 1_000), status = streaming),
                stepOf("a2", "a1", thinkingOf("Final", startedAt = 2_000), status = streaming),
            )
        val closedFinal =
            listOf(
                stepOf("a1", "q1", thinkingOf("Earlier", startedAt = 1_000), status = streaming),
                stepOf("a2", "a1", thinkingOf("Final", 2_000, 3_000), status = streaming),
            )

        assertEquals(listOf(false, true), buildTurnSteps(openFinal, open = true).map { it.running })
        assertEquals(
            listOf(false, false),
            buildTurnSteps(openFinal, open = false).map { it.running },
        )
        assertEquals(
            listOf(false, false),
            buildTurnSteps(closedFinal, open = true).map { it.running },
        )
    }

    @Test
    fun stepsKeepBlockOrderAndPairEachCallWithTheResultBeforeTheNextStep() {
        val webSearch =
            ContentBlock.WebSearch(WebSearchBlock(id = "w1", query = "q", sources = emptyList()))
        val items =
            listOf(
                stepOf(
                    "a1",
                    "q1",
                    thinkingOf("Plan 1", 100, 200),
                    callOf("c1"),
                    textOf("Intermediate"),
                    webSearch,
                    textOf(""),
                    thinkingOf("Plan 2", 300, 400),
                    callOf("c2", "read_file", """{"path":"a.kt"}"""),
                ),
                resultOf("t1", "a1", "c1", output = "first"),
                userMessage("x1", "a1", "", null).copy(role = MessageRole.TOOL),
                resultOf("t2", "x1", "c2", output = "val a = 1"),
                stepOf(
                    "a2",
                    "t2",
                    thinkingOf("More", startedAt = 500),
                    callOf("c1"),
                    status = streaming,
                ),
                resultOf("t3", "a2", "c1", output = "second"),
            )

        val steps = buildTurnSteps(items, open = true)

        assertEquals(
            listOf("a1:thinking:0", "c1", "a1:thinking:5", "c2", "a2:thinking:0", "c1"),
            steps.map { it.id },
        )
        assertEquals(listOf(true, false, true, false, true, false), steps.map { it.plainArgument })
        assertEquals(
            listOf(
                StepDetail.Output("first"),
                StepDetail.Code("val a = 1", "kotlin"),
                StepDetail.Output("second"),
            ),
            steps.filter { it.toolName != null }.map { it.detail },
        )
        assertEquals(emptyList(), buildTurnSteps(emptyList(), open = false))
        assertEquals(emptyList(), buildTurnSteps(listOf(resultOf("t0", null, "c0")), open = false))
    }

    @Test
    fun aCallRunsUntilItsResultSettlesOrWhileItsOpenTurnWaitsForTheResult() {
        val call = stepOf("a1", "q1", callOf("c1"), callOf("c2"))
        val running =
            resultOf("tool-call:c1", "a1", "c1", output = "partial").copy(status = streaming)

        fun states(open: Boolean, vararg results: Message) =
            buildTurnSteps(listOf(call) + results, open).map {
                Triple(it.id, it.running, it.detail)
            }

        assertEquals(
            listOf(
                Triple("c1", true, StepDetail.Output("partial")),
                Triple("c2", true, StepDetail.Output("")),
            ),
            states(open = true, running),
        )
        assertEquals(
            listOf(
                Triple("c1", false, StepDetail.Output("out")),
                Triple("c2", false, StepDetail.Output("")),
            ),
            states(open = false, resultOf("t1", "a1", "c1")),
        )
    }

    @Test
    fun aSettledResultIsDescribedOnceWithItsTimesWhileItsCallStaysTheSame() {
        val call = stepOf("a1", "q1", callOf("c1"))
        val result =
            resultOf("t1", "a1", "c1").let { base ->
                base.copy(
                    blocks = base.blocks + thinkingOf("meta", 1L, 2L),
                    toolResult = base.toolResult?.copy(startedAt = 1_000L, finishedAt = 1_500L),
                )
            }

        val first = buildTurnSteps(listOf(call, result), open = false).single()
        val again = buildTurnSteps(listOf(call, result), open = true).single()
        val recalled =
            buildTurnSteps(listOf(stepOf("a1", "q1", callOf("c1")), result), open = false).single()

        assertSame(first, again)
        assertEquals(1_000L to 1_500L, first.startedAt to first.finishedAt)
        assertEquals(StepDetail.Output("out"), first.detail)
        assertNotSame(first, recalled)
        assertEquals(first, recalled)
    }

    @Test
    fun aFailedCallIsSelfHealedOnlyWhenALaterCallSucceedsOrALaterStepEndsTheReply() {
        fun healed(vararg items: Message) =
            buildTurnSteps(items.toList(), open = false).map { it.isError to it.selfHealed }

        assertEquals(
            listOf(true to true, false to false),
            healed(
                stepOf("a1", "q1", callOf("c1"), callOf("c2")),
                resultOf("t1", "a1", "c1", isError = true),
                resultOf("t2", "t1", "c2"),
            ),
        )
        assertEquals(
            listOf(true to true),
            healed(
                stepOf("a1", "q1", callOf("c1")),
                resultOf("t1", "a1", "c1", isError = true),
                stepOf("a2", "t1"),
            ),
        )
        assertEquals(
            listOf(true to false),
            healed(
                stepOf("a1", "q1", callOf("c1")),
                resultOf("t1", "a1", "c1", isError = true),
                stepOf("a2", "t1", status = MessageStatus.ERROR),
            ),
        )
        assertEquals(
            listOf(true to false, false to false),
            buildTurnSteps(
                    listOf(
                        stepOf("a1", "q1", callOf("c1"), callOf("c2"), status = streaming),
                        resultOf("t1", "a1", "c1", isError = true),
                    ),
                    open = true,
                )
                .map { it.isError to it.selfHealed },
        )
    }

    @Test
    fun aFailedCallOfAnEarlierStepHealsOnlyOnceTheTurnCloses() {
        val items =
            listOf(
                stepOf("a1", "q1", callOf("c1")),
                resultOf("t1", "a1", "c1", isError = true),
                stepOf("a2", "t1", status = streaming),
            )

        assertEquals(
            listOf(true to false),
            buildTurnSteps(items, open = true).map { it.isError to it.selfHealed },
        )
        assertEquals(
            listOf(true to true),
            buildTurnSteps(items, open = false).map { it.isError to it.selfHealed },
        )
    }
}
