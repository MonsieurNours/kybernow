package fr.leslignesclaires.kybernow.ui.settings

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.ui.home.duration
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import kotlin.math.min

/** « 42 min », « 1 h 12 », « 25 s ». */
@Composable
internal fun lasted(seconds: Long) = if (seconds < 60) stringResource(R.string.last_seconds, seconds.toInt()) else duration(seconds)

/** « aujourd'hui », « hier », « 12 octobre », « 12 octobre 2025 ». */
@Composable
internal fun moment(at: Long, now: Long): String {
    val locale = LocalConfiguration.current.locales[0]
    val zone = ZoneId.systemDefault()
    val day = Instant.ofEpochMilli(at).atZone(zone).toLocalDate()
    val today = Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
    return when {
        day == today -> stringResource(R.string.last_today)
        day == today.minusDays(1) -> stringResource(R.string.last_yesterday)
        day.year == today.year -> day.format(DateTimeFormatter.ofPattern("d MMMM", locale))
        else -> day.format(DateTimeFormatter.ofPattern("d MMMM yyyy", locale))
    }
}

