package io.github.mistvesper.lemma.ui.session

import io.github.mistvesper.lemma.client.sampleSession
import io.github.mistvesper.lemma.surface.ListedSession
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toInstant

class SessionGroupsTest {

    private val shanghai = TimeZone.of("Asia/Shanghai")
    private val today = LocalDate(2026, 11, 6)

    private fun at(day: Int, hour: Int, minute: Int = 0): Long =
        LocalDateTime(2026, 11, day, hour, minute).toInstant(shanghai).toEpochMilliseconds()

    private fun listed(id: String, updatedAt: Long) =
        ListedSession(sampleSession(id, updatedAt = updatedAt), marker = null)

    @Test
    fun sessionsGroupByLocalDayInTheOrderOfTheList() {
        val sessions =
            listOf(
                listed("today-noon", at(day = 6, hour = 12)),
                listed("today-morning", at(day = 6, hour = 0)),
                listed("yesterday-night", at(day = 5, hour = 23, minute = 59)),
                listed("six-days", at(day = 6, hour = 23).minusDays(6)),
                listed("seven-days", at(day = 6, hour = 8).minusDays(7)),
                listed("earlier", at(day = 6, hour = 12).minusDays(30)),
            )

        val groups = groupSessions(sessions, today, shanghai)

        assertEquals(
            listOf(
                SessionPeriod.Today to listOf("today-noon", "today-morning"),
                SessionPeriod.Yesterday to listOf("yesterday-night"),
                SessionPeriod.Last7Days to listOf("six-days"),
                SessionPeriod.Earlier to listOf("seven-days", "earlier"),
            ),
            groups.map { group -> group.period to group.sessions.map { it.session.id } },
        )
    }

    @Test
    fun aSessionUpdatedAfterTodayCountsAsToday() {
        val groups =
            groupSessions(
                listOf(listed("clock-skew", at(7, 9))),
                today,
                shanghai,
            )

        assertEquals(listOf(SessionPeriod.Today), groups.map { it.period })
    }

    @Test
    fun sessionTimesShortenByHowRecentTheyAre() {
        assertEquals("09:05", formatSessionTime(at(6, 9, 5), today, shanghai))
        assertEquals("11-05", formatSessionTime(at(5, 23), today, shanghai))
        assertEquals("2025-11-06", formatSessionTime(at(6, 8).minusDays(365), today, shanghai))
        assertEquals("", formatSessionTime(0, today, shanghai))
    }
}

private fun Long.minusDays(days: Int): Long = this - days * 24L * 60 * 60 * 1000
