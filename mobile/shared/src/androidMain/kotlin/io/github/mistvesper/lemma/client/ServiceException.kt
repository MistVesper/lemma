package io.github.mistvesper.lemma.client

/** A failed call to a Lemma service; [failure] says why. */
class ServiceException(val failure: ClientFailure, cause: Throwable? = null) :
    Exception(failure.detail, cause)
