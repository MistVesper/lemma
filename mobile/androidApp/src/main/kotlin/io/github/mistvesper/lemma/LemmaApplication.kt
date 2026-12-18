package io.github.mistvesper.lemma

import android.app.Application
import com.russhwolf.settings.SharedPreferencesSettings
import io.github.mistvesper.lemma.crash.CrashLog
import io.github.mistvesper.lemma.data.SettingsRepository
import io.github.mistvesper.lemma.engine.PlatformVerifier
import io.github.mistvesper.lemma.network.AndroidEngineOpener
import java.io.File

/** Holds the settings and engine opener that every activity of the process shares. */
class LemmaApplication : Application() {

    val settings by lazy {
        SettingsRepository(
            SharedPreferencesSettings(
                getSharedPreferences("${packageName}_preferences", MODE_PRIVATE)
            )
        )
    }

    private val installPlatformVerifier: () -> Unit = { PlatformVerifier.install(this) }

    val engineOpener by lazy {
        AndroidEngineOpener(filesDir.absolutePath, installPlatformVerifier)
    }

    override fun onCreate() {
        super.onCreate()
        Thread.setDefaultUncaughtExceptionHandler(
            CrashLog(File(filesDir, "logs"), Thread.getDefaultUncaughtExceptionHandler())
        )
    }
}
