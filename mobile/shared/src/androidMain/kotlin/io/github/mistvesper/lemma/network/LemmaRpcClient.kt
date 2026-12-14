package io.github.mistvesper.lemma.network

import com.connectrpc.ProtocolClientConfig
import com.connectrpc.extensions.GoogleJavaLiteProtobufStrategy
import com.connectrpc.impl.ProtocolClient
import com.connectrpc.okhttp.ConnectOkHttpClient
import com.connectrpc.simpleTimeouts
import io.github.mistvesper.gen.lemma.v1.AgentServiceClient
import io.github.mistvesper.gen.lemma.v1.ProviderServiceClient
import io.github.mistvesper.gen.lemma.v1.SessionServiceClient
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.Dispatchers
import okhttp3.Interceptor
import okhttp3.OkHttpClient

/**
 * Connect clients of the Lemma services at [host], applying [transport] to every request. Unary
 * calls time out after 10 seconds; server streams stay open until the engine ends them.
 */
@Suppress("InjectDispatcher")
class LemmaRpcClient(host: String, transport: Interceptor) {
    private val okHttpClient =
        ConnectOkHttpClient.configureClient(OkHttpClient.Builder().addInterceptor(transport))
            .build()

    private val protocolClient =
        ProtocolClient(
            httpClient = ConnectOkHttpClient(okHttpClient),
            config =
                ProtocolClientConfig(
                    host = host,
                    serializationStrategy = GoogleJavaLiteProtobufStrategy(),
                    ioCoroutineContext = Dispatchers.IO,
                    timeoutOracle = simpleTimeouts(unaryTimeout = 10.seconds, streamTimeout = null),
                ),
        )

    val agent = AgentServiceClient(protocolClient)
    val session = SessionServiceClient(protocolClient)
    val provider = ProviderServiceClient(protocolClient)
}
