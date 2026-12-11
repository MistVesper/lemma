package io.github.mistvesper.lemma.network

import io.github.mistvesper.gen.lemma.v1.BlockDelta
import io.github.mistvesper.gen.lemma.v1.InputDelivery
import io.github.mistvesper.gen.lemma.v1.InputDisposition
import io.github.mistvesper.gen.lemma.v1.QueuedInput
import io.github.mistvesper.gen.lemma.v1.SendInputResponse
import io.github.mistvesper.gen.lemma.v1.SessionEvent
import io.github.mistvesper.gen.lemma.v1.StepStarted
import io.github.mistvesper.gen.lemma.v1.TurnStarted
import io.github.mistvesper.lemma.client.AgentStreamEvent
import io.github.mistvesper.lemma.client.ClientInputDelivery
import io.github.mistvesper.lemma.client.ClientInputDisposition
import io.github.mistvesper.lemma.client.ClientQueuedInput
import io.github.mistvesper.lemma.client.ClientSendInputResult

internal fun ClientInputDelivery.toProto(): InputDelivery =
    when (this) {
        ClientInputDelivery.Start -> InputDelivery.INPUT_DELIVERY_START
        ClientInputDelivery.Steer -> InputDelivery.INPUT_DELIVERY_STEER
        ClientInputDelivery.FollowUp -> InputDelivery.INPUT_DELIVERY_FOLLOW_UP
    }

internal fun SendInputResponse.toClient(): ClientSendInputResult =
    ClientSendInputResult(messageId = messageId, disposition = disposition.toClient())

internal fun SessionEvent.toStreamEvent(): AgentStreamEvent {
    val at = if (hasOccurredAt()) occurredAt.epochMillis() else null
    val kind: SessionEvent.KindCase = kindCase
    return when (kind) {
        SessionEvent.KindCase.TURN_STARTED -> turnStarted.toStreamEvent(seq, at)
        SessionEvent.KindCase.STEP_STARTED -> stepStarted.toStreamEvent(seq, at)
        SessionEvent.KindCase.BLOCK_DELTA -> blockDelta.toStreamEvent(seq, at)
        SessionEvent.KindCase.TOOL_CALL_STARTED ->
            AgentStreamEvent.ToolCallStarted(
                seq = seq,
                blockIndex = toolCallStarted.blockIndex,
                callId = toolCallStarted.callId,
                name = toolCallStarted.name,
                arguments = toolCallStarted.arguments,
                occurredAt = at,
            )
        SessionEvent.KindCase.TOOL_CALL_UPDATED ->
            AgentStreamEvent.ToolCallUpdated(
                seq = seq,
                callId = toolCallUpdated.callId,
                outputDelta = toolCallUpdated.outputDelta,
                occurredAt = at,
            )
        SessionEvent.KindCase.TOOL_CALL_FINISHED ->
            AgentStreamEvent.ToolCallFinished(
                seq = seq,
                callId = toolCallFinished.callId,
                content = toolCallFinished.content,
                isError = toolCallFinished.isError,
                details = toolCallFinished.details,
                occurredAt = at,
            )
        SessionEvent.KindCase.QUEUE_UPDATED ->
            AgentStreamEvent.QueueUpdated(seq, queueUpdated.itemsList.map { it.toClient() }, at)
        SessionEvent.KindCase.TURN_DONE -> AgentStreamEvent.TurnDone(seq, at)
        SessionEvent.KindCase.TURN_ABORTED -> AgentStreamEvent.TurnAborted(seq, at)
        SessionEvent.KindCase.TURN_ERROR -> AgentStreamEvent.TurnError(seq, turnError.message, at)
        SessionEvent.KindCase.WEB_SEARCH_STARTED,
        SessionEvent.KindCase.WEB_SEARCH_FINISHED,
        SessionEvent.KindCase.KIND_NOT_SET -> AgentStreamEvent.Unknown(seq, at)
    }
}

private fun TurnStarted.toStreamEvent(seq: Long, at: Long?) =
    AgentStreamEvent.TurnStarted(
        seq = seq,
        messageId = messageId,
        parentId = if (hasParentId()) parentId else null,
        content = content,
        providerId = providerId,
        model = model,
        occurredAt = at,
    )

private fun StepStarted.toStreamEvent(seq: Long, at: Long?) =
    AgentStreamEvent.StepStarted(seq, messageId, parentId, providerId, model, at)

private fun BlockDelta.toStreamEvent(seq: Long, at: Long?): AgentStreamEvent {
    val part: BlockDelta.PartCase = partCase
    return when (part) {
        BlockDelta.PartCase.TEXT -> AgentStreamEvent.TextDelta(seq, blockIndex, text.content, at)
        BlockDelta.PartCase.THINKING ->
            AgentStreamEvent.ThinkingDelta(seq, blockIndex, thinking.content, at)
        BlockDelta.PartCase.PART_NOT_SET -> AgentStreamEvent.Unknown(seq, at)
    }
}

private fun InputDisposition.toClient(): ClientInputDisposition =
    when (this) {
        InputDisposition.INPUT_DISPOSITION_QUEUED_STEER -> ClientInputDisposition.QueuedSteer
        InputDisposition.INPUT_DISPOSITION_QUEUED_FOLLOW_UP -> ClientInputDisposition.QueuedFollowUp
        InputDisposition.INPUT_DISPOSITION_STARTED,
        InputDisposition.INPUT_DISPOSITION_UNSPECIFIED,
        InputDisposition.UNRECOGNIZED -> ClientInputDisposition.Started
    }

private fun QueuedInput.toClient(): ClientQueuedInput =
    ClientQueuedInput(
        messageId = messageId,
        content = content,
        providerId = providerId,
        model = model,
        delivery = delivery.toClient(),
    )

private fun InputDelivery.toClient(): ClientInputDelivery =
    when (this) {
        InputDelivery.INPUT_DELIVERY_STEER -> ClientInputDelivery.Steer
        InputDelivery.INPUT_DELIVERY_FOLLOW_UP -> ClientInputDelivery.FollowUp
        InputDelivery.INPUT_DELIVERY_START,
        InputDelivery.INPUT_DELIVERY_UNSPECIFIED,
        InputDelivery.UNRECOGNIZED -> ClientInputDelivery.Start
    }
