package io.github.mistvesper.lemma.engine

import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.runBlocking
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.junit.Rule
import org.junit.rules.TemporaryFolder

class EngineTest {

    @get:Rule val dataDir: TemporaryFolder = TemporaryFolder.builder().assureDeletion().build()

    private lateinit var engine: Engine
    private lateinit var authedClient: OkHttpClient

    @BeforeTest
    fun setUp() {
        engine = runBlocking { Engine.open(dataDir.newFolder().path) }
        authedClient = OkHttpClient.Builder().addInterceptor(engine.bearerInterceptor).build()
    }

    @AfterTest
    fun tearDown() {
        runBlocking { engine.close() }
    }

    @Test
    fun aLoopbackRequestWithBearerAuthIsAnsweredWithItsBody() {
        val request =
            Request.Builder()
                .url("${engine.baseUrl}/lemma.v1.ProviderService/ListProviders")
                .header("Content-Type", "application/json")
                .post("{}".toRequestBody("application/json".toMediaType()))
                .build()

        authedClient.newCall(request).execute().use { response ->
            assertEquals(200, response.code)
            assertTrue(response.body.string().startsWith("""{"providers":["""))
        }
    }

    @Test
    fun aLoopbackRequestWithoutBearerAuthIsRejected() {
        val request =
            Request.Builder()
                .url("${engine.baseUrl}/lemma.v1.ProviderService/ListProviders")
                .header("Content-Type", "application/json")
                .post("{}".toRequestBody("application/json".toMediaType()))
                .build()

        OkHttpClient().newCall(request).execute().use { response ->
            assertEquals(401, response.code)
        }
    }
}
