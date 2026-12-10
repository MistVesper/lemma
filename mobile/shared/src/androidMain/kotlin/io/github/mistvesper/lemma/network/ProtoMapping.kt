package io.github.mistvesper.lemma.network

import com.google.protobuf.Timestamp
import io.github.mistvesper.gen.lemma.v1.AnthropicBoolFeature
import io.github.mistvesper.gen.lemma.v1.AnthropicFeatures
import io.github.mistvesper.gen.lemma.v1.AnthropicTokenLimitFeature
import io.github.mistvesper.gen.lemma.v1.ApiFormat as ProtoApiFormat
import io.github.mistvesper.gen.lemma.v1.ContentBlock
import io.github.mistvesper.gen.lemma.v1.GeminiBoolFeature
import io.github.mistvesper.gen.lemma.v1.GeminiFeatures
import io.github.mistvesper.gen.lemma.v1.Message
import io.github.mistvesper.gen.lemma.v1.MessageStatus as ProtoMessageStatus
import io.github.mistvesper.gen.lemma.v1.Model
import io.github.mistvesper.gen.lemma.v1.OpenaiBoolFeature
import io.github.mistvesper.gen.lemma.v1.OpenaiChatFeatures
import io.github.mistvesper.gen.lemma.v1.OpenaiResponsesFeatures
import io.github.mistvesper.gen.lemma.v1.Provider
import io.github.mistvesper.gen.lemma.v1.ProviderSource
import io.github.mistvesper.gen.lemma.v1.Session
import io.github.mistvesper.gen.lemma.v1.ToolResult
import io.github.mistvesper.gen.lemma.v1.WebProvider
import io.github.mistvesper.lemma.client.ApiFormat
import io.github.mistvesper.lemma.client.ClientContentBlock
import io.github.mistvesper.lemma.client.ClientCustomProvider
import io.github.mistvesper.lemma.client.ClientMessage
import io.github.mistvesper.lemma.client.ClientModel
import io.github.mistvesper.lemma.client.ClientPredefinedProvider
import io.github.mistvesper.lemma.client.ClientProvider
import io.github.mistvesper.lemma.client.ClientSession
import io.github.mistvesper.lemma.client.ClientToolResult
import io.github.mistvesper.lemma.client.ClientWebProvider
import io.github.mistvesper.lemma.client.ClientWebProviderKind
import io.github.mistvesper.lemma.client.MessageStatus
import kotlin.time.Duration.Companion.nanoseconds
import kotlin.time.Duration.Companion.seconds

internal fun Provider.toClient(): ClientProvider =
    ClientProvider(
        id = id,
        enabled = enabled,
        apiKey = apiKey,
        source =
            when (source) {
                ProviderSource.PROVIDER_SOURCE_PREDEFINED ->
                    ClientPredefinedProvider(
                        identifier = identifier,
                        name = name,
                        apiFormat = apiFormat.toClient(),
                        models = modelsList.map { it.toClient() },
                    )
                ProviderSource.PROVIDER_SOURCE_CUSTOM ->
                    ClientCustomProvider(
                        identifier = identifier,
                        name = name,
                        apiFormat = apiFormat.toClient(),
                        baseUrl = baseUrl,
                        apiPath = apiPath,
                        models = modelsList.map { it.toClient() },
                    )
                ProviderSource.PROVIDER_SOURCE_UNSPECIFIED,
                ProviderSource.UNRECOGNIZED ->
                    throw IllegalArgumentException("Provider source is not set")
            },
    )

internal fun WebProvider.toClient(): ClientWebProvider =
    ClientWebProvider(
        id = id,
        kind = kind.toClient(),
        name = name,
        enabled = enabled,
        apiKey = apiKey,
        searchRank = searchRank,
        fetchRank = fetchRank,
    )

internal fun ApiFormat.toProto(): ProtoApiFormat =
    when (this) {
        ApiFormat.OpenAi -> ProtoApiFormat.API_FORMAT_OPENAI
        ApiFormat.OpenAiResponses -> ProtoApiFormat.API_FORMAT_OPENAI_RESPONSES
        ApiFormat.Anthropic -> ProtoApiFormat.API_FORMAT_ANTHROPIC
        ApiFormat.Gemini -> ProtoApiFormat.API_FORMAT_GEMINI
    }

private const val NEW_ANTHROPIC_MODEL_MAX_TOKENS = 32_768

internal fun ClientModel.toProto(apiFormat: ApiFormat = ApiFormat.OpenAi): Model {
    val builder = Model.newBuilder().setId(id).setName(id).setEnabled(true)
    val streamOn = OpenaiBoolFeature.newBuilder().setDefaultValue(true).build()
    val storeOff = OpenaiBoolFeature.newBuilder().setDefaultValue(false).build()
    return when (apiFormat) {
        ApiFormat.OpenAi ->
            builder
                .setOpenaiChat(
                    OpenaiChatFeatures.newBuilder()
                        .setTools(toolCalling)
                        .setStreamIncludeUsage(true)
                        .setStream(streamOn)
                        .build()
                )
                .build()
        ApiFormat.OpenAiResponses ->
            builder
                .setOpenaiResponses(
                    OpenaiResponsesFeatures.newBuilder()
                        .setTools(toolCalling)
                        .setStream(streamOn)
                        .setStore(storeOff)
                        .build()
                )
                .build()
        ApiFormat.Anthropic ->
            builder
                .setAnthropic(
                    AnthropicFeatures.newBuilder()
                        .setTools(toolCalling)
                        .setStream(AnthropicBoolFeature.newBuilder().setDefaultValue(true).build())
                        .setMaxTokens(
                            AnthropicTokenLimitFeature.newBuilder()
                                .setMax(NEW_ANTHROPIC_MODEL_MAX_TOKENS)
                                .setDefaultValue(NEW_ANTHROPIC_MODEL_MAX_TOKENS)
                                .build()
                        )
                        .build()
                )
                .build()
        ApiFormat.Gemini ->
            builder
                .setGemini(
                    GeminiFeatures.newBuilder()
                        .setTools(toolCalling)
                        .setStream(GeminiBoolFeature.newBuilder().setDefaultValue(true).build())
                        .setStore(GeminiBoolFeature.newBuilder().setDefaultValue(false).build())
                        .build()
                )
                .build()
    }
}

internal fun Session.toClient(): ClientSession =
    ClientSession(
        id = id,
        title = title,
        updatedAt = updatedAt.epochMillis(),
        activeMessageId = if (hasActiveMessageId()) activeMessageId else null,
    )

internal fun Message.toClient(): ClientMessage =
    ClientMessage(
        id = id,
        role = role,
        blocks = blocksList.mapNotNull { it.toClientOrNull() },
        status = status.toClient(),
        error = error,
        providerId = providerId.ifBlank { null },
        model = model.ifBlank { null },
        toolResult = if (hasToolResult()) toolResult.toClient() else null,
        parentId = if (hasParentId()) parentId else null,
        label = label.ifBlank { null },
        createdAt = if (hasCreatedAt()) createdAt.epochMillis() else null,
    )

internal fun Timestamp.epochMillis(): Long =
    (seconds.seconds + nanos.nanoseconds).inWholeMilliseconds

private fun ContentBlock.toClientOrNull(): ClientContentBlock? {
    val kind: ContentBlock.KindCase = kindCase
    return when (kind) {
        ContentBlock.KindCase.TEXT -> ClientContentBlock.Text(text.text)
        ContentBlock.KindCase.THINKING ->
            ClientContentBlock.Thinking(
                thinking = thinking.thinking,
                startedAt = if (thinking.hasStartedAt()) thinking.startedAt.epochMillis() else null,
                finishedAt =
                    if (thinking.hasFinishedAt()) thinking.finishedAt.epochMillis() else null,
            )
        ContentBlock.KindCase.TOOL_CALL ->
            ClientContentBlock.ToolCall(
                id = toolCall.id,
                name = toolCall.name,
                arguments = toolCall.arguments,
            )
        ContentBlock.KindCase.WEB_SEARCH,
        ContentBlock.KindCase.KIND_NOT_SET -> null
    }
}

private fun ToolResult.toClient(): ClientToolResult =
    ClientToolResult(
        toolCallId = toolCallId,
        toolName = toolName,
        isError = isError,
        details = details,
        startedAt = if (hasStartedAt()) startedAt.epochMillis() else null,
        finishedAt = if (hasFinishedAt()) finishedAt.epochMillis() else null,
    )

private fun ProtoApiFormat.toClient(): ApiFormat =
    when (this) {
        ProtoApiFormat.API_FORMAT_OPENAI -> ApiFormat.OpenAi
        ProtoApiFormat.API_FORMAT_OPENAI_RESPONSES -> ApiFormat.OpenAiResponses
        ProtoApiFormat.API_FORMAT_ANTHROPIC -> ApiFormat.Anthropic
        ProtoApiFormat.API_FORMAT_GEMINI -> ApiFormat.Gemini
        ProtoApiFormat.API_FORMAT_UNSPECIFIED,
        ProtoApiFormat.UNRECOGNIZED -> throw IllegalArgumentException("Unknown API format: $this")
    }

private fun WebProvider.Kind.toClient(): ClientWebProviderKind =
    when (this) {
        WebProvider.Kind.KIND_NATIVE -> ClientWebProviderKind.Native
        WebProvider.Kind.KIND_EXA -> ClientWebProviderKind.Exa
        WebProvider.Kind.KIND_DEEPSEEK -> ClientWebProviderKind.DeepSeek
        WebProvider.Kind.KIND_UNSPECIFIED,
        WebProvider.Kind.UNRECOGNIZED ->
            throw IllegalArgumentException("Unknown web provider kind: $this")
    }

private fun Model.toClient(): ClientModel {
    val tools =
        when (featuresCase) {
            Model.FeaturesCase.OPENAI_CHAT -> openaiChat.tools
            Model.FeaturesCase.OPENAI_RESPONSES -> openaiResponses.tools
            Model.FeaturesCase.ANTHROPIC -> anthropic.tools
            Model.FeaturesCase.GEMINI -> gemini.tools
            Model.FeaturesCase.FEATURES_NOT_SET -> false
        }
    return ClientModel(id = id, toolCalling = tools)
}

private fun ProtoMessageStatus.toClient(): MessageStatus =
    when (this) {
        ProtoMessageStatus.MESSAGE_STATUS_ABORTED -> MessageStatus.Aborted
        ProtoMessageStatus.MESSAGE_STATUS_ERROR -> MessageStatus.Error
        ProtoMessageStatus.MESSAGE_STATUS_DONE,
        ProtoMessageStatus.MESSAGE_STATUS_UNSPECIFIED,
        ProtoMessageStatus.UNRECOGNIZED -> MessageStatus.Done
    }
