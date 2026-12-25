package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.client.FakeLemmaApi.Call
import io.github.mistvesper.lemma.core.Reply
import io.github.mistvesper.lemma.core.Request

/** Answers a [request] of an open session, recorded under the name of the request. */
internal suspend fun FakeLemmaApi.answerOpenSession(request: Request): Reply =
    when (request) {
        is Request.ListMessages -> {
            val sessionId = request.v1.sessionId
            calls += Call("listMessages", sessionId)
            Reply.ListMessages(onListMessages(sessionId))
        }
        is Request.SetSessionLeaf -> {
            val (sessionId, leafId) = request.v1
            calls += Call("setSessionLeaf", sessionId, leafId)
            onSetSessionLeaf(sessionId, leafId)
            Reply.SetSessionLeaf(sampleSession(sessionId).copy(leafId = leafId))
        }
        is Request.SetMessageLabel -> {
            val (sessionId, messageId, label) = request.v1
            calls += Call("setMessageLabel", sessionId, messageId, label)
            Reply.SetMessageLabel(onSetMessageLabel(sessionId, messageId, label))
        }
        is Request.SendInput -> {
            calls += Call("sendInput", request.v1)
            Reply.SendInput(onSendInput(request.v1))
        }
        is Request.AbortSession -> {
            calls += Call("abortSession", request.v1.sessionId)
            onAbortSession(request.v1.sessionId)
            Reply.AbortSession
        }
        is Request.TakeControl -> Reply.TakeControl(takeControl(request.v1.sessionId))
        is Request.ReleaseControl -> {
            releaseControl(request.v1.sessionId)
            Reply.ReleaseControl
        }
        else -> error("an open session never sends $request")
    }
