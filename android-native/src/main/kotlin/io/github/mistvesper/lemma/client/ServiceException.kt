package io.github.mistvesper.lemma.client

import io.github.mistvesper.lemma.surface.ClientFailure

/** A failed call to a Lemma service; [failure] says why. */
class ServiceException(val failure: ClientFailure, cause: Throwable? = null) :
    Exception(failure.detail, cause)

/** The raw diagnostic a copy action offers; empty when the engine gave no answer. */
val ClientFailure.detail: String
    get() = if (this is ClientFailure.Answered) v1.detail else ""
