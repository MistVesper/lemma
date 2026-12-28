package io.github.mistvesper.lemma.e2e

import android.graphics.Bitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.onRoot
import java.io.File
import kotlin.time.Duration
import kotlin.time.TimeSource
import org.json.JSONArray
import org.json.JSONObject
import org.junit.rules.TestWatcher
import org.junit.runner.Description

/**
 * Records the steps of each journey as the frames and manifest that `just journeys-atlas` reads.
 * The manifest has the format of `e2e/harness/journey-manifest.ts`, and only a passed journey has
 * one. Each journey starts with a garbage collection, because Robolectric draws an empty window at
 * random while the windows of earlier tests are uncollected.
 */
class JourneyRecorder(
    private val compose: ComposeContentTestRule,
    private val vendor: ScriptedVendor,
) : TestWatcher() {
    private val directory = File(repository, "tmp/reports/journeys/android")
    private val steps = JSONArray()
    private var startedAt = TimeSource.Monotonic.markNow()
    private var slug = ""
    private var seenRequests = 0

    @Suppress("ExplicitGarbageCollectionCall")
    override fun starting(description: Description) {
        System.gc()
        slug = slugOf(description.methodName)
        startedAt = TimeSource.Monotonic.markNow()
        directory.mkdirs()
        directory
            .listFiles { file -> file.name == "$slug.json" || file.name.startsWith("$slug-step-") }
            .orEmpty()
            .forEach { it.delete() }
    }

    /**
     * Runs [body], then captures the window and the chat requests the vendor received since the
     * previous step. [key] names the same step in every client.
     */
    fun step(key: String, label: String, body: () -> Unit) {
        body()
        compose.waitForIdle()
        val index = steps.length() + 1
        val screenshot = "$slug-step-${index.toString().padStart(2, '0')}.png"
        val frame = compose.onRoot().captureToImage().asAndroidBitmap()
        File(directory, screenshot).outputStream().use { out ->
            check(frame.compress(Bitmap.CompressFormat.PNG, 100, out)) {
                "$screenshot is not written"
            }
        }
        val received = vendor.requests.drop(seenRequests)
        seenRequests += received.size
        steps.put(
            JSONObject()
                .put("index", index)
                .put("key", key)
                .put("label", label)
                .put("screenshotFile", screenshot)
                .put("viewport", viewport(frame))
                .put("requestsCaptured", JSONArray(received.map(::summaryOf)))
        )
    }

    override fun succeeded(description: Description) {
        writeManifest(description, startedAt.elapsedNow())
    }

    private fun writeManifest(description: Description, duration: Duration) {
        val source = "android-native/src/test/kotlin/${description.className.replace('.', '/')}.kt"
        val featureIds = featureIdsOf(File(repository, source).readText(), description.methodName)
        val manifest =
            JSONObject()
                .put("client", "android")
                .put("file", source)
                .put("title", description.methodName)
                .put("featureIds", JSONArray(featureIds))
                .put("durationMs", duration.inWholeMilliseconds)
                .put("steps", steps)
        File(directory, "$slug.json").writeText("${manifest.toString(4)}\n")
    }

    /** The size of [frame] in dp. */
    private fun viewport(frame: Bitmap): JSONObject {
        val density = compose.density.density
        return JSONObject()
            .put("width", (frame.width / density).toInt())
            .put("height", (frame.height / density).toInt())
    }

    private companion object {
        val repository: File =
            File(checkNotNull(System.getProperty("lemma.e2e.repliesDir")), "../..").canonicalFile
        val wordStart = Regex("(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])")
        val featureTag = Regex("""@feature:(\S+)""")

        fun slugOf(function: String): String = function.replace(wordStart, "-").lowercase()

        /** The ids of the feature tags in the KDoc of the test [function] in [source]. */
        fun featureIdsOf(source: String, function: String): List<String> {
            val kdoc = source.substringBefore("fun $function(").substringAfterLast("/**")
            return featureTag.findAll(kdoc).map { it.groupValues[1] }.toList()
        }

        fun summaryOf(request: JSONObject): JSONObject =
            JSONObject()
                .put("model", request.getString("model"))
                .put("stream", request.getBoolean("stream"))
                .put("lastUserText", request.lastUserContent())
    }
}
