package io.github.mistvesper.lemma.client

import io.github.mistvesper.gen.lemma.v1.Failure

/** A failed call to a Lemma service; [failure] says why. */
class ServiceException(val failure: Failure, cause: Throwable? = null) :
    Exception(failure.detail, cause)
