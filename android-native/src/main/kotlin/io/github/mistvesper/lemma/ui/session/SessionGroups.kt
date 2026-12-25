package io.github.mistvesper.lemma.ui.session

import io.github.mistvesper.lemma.surface.ListedSession
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit

private val clockFormat = DateTimeFormatter.ofPattern("HH:mm")
private val monthDayFormat = DateTimeFormatter.ofPattern("MM-dd")
private val dateFormat = DateTimeFormatter.ofPattern("yyyy-MM-dd")

/** How long ago a session was last updated, by calendar day. */
internal enum class SessionPeriod {
    Today,
    Yesterday,
    Last7Days,
    Earlier,
}

internal data class SessionGroup(val period: SessionPeriod, val sessions: List<ListedSession>)

/**
 * [sessions] grouped by the day in [timeZone] of their last update relative to [today], keeping
 * their order; empty groups are left out.
 */
internal fun groupSessions(
    sessions: List<ListedSession>,
    today: LocalDate,
    timeZone: ZoneId,
): List<SessionGroup> {
    val byPeriod = sessions.groupBy { listed ->
        val updatedAt = Instant.ofEpochMilli(listed.session.updatedAt).atZone(timeZone)
        val days = ChronoUnit.DAYS.between(updatedAt.toLocalDate(), today)
        when {
            days <= 0 -> SessionPeriod.Today
            days == 1L -> SessionPeriod.Yesterday
            days <= 6 -> SessionPeriod.Last7Days
            else -> SessionPeriod.Earlier
        }
    }
    return SessionPeriod.entries.mapNotNull { period ->
        byPeriod[period]?.let { SessionGroup(period, it) }
    }
}

/**
 * The compact time in [timeZone] of [updatedAt], an epoch millisecond: `HH:mm` on [today], `MM-DD`
 * in its year, else `YYYY-MM-DD`; empty when [updatedAt] is unset.
 */
internal fun formatSessionTime(updatedAt: Long, today: LocalDate, timeZone: ZoneId): String {
    if (updatedAt <= 0) return ""
    val time = Instant.ofEpochMilli(updatedAt).atZone(timeZone)
    val format =
        when {
            time.toLocalDate() == today -> clockFormat
            time.year == today.year -> monthDayFormat
            else -> dateFormat
        }
    return time.format(format)
}
