package io.github.mistvesper.lemma

import org.junit.rules.TestWatcher
import org.junit.runner.Description

/**
 * Collects unreferenced native Robolectric windows before a pixel-capture test creates its own
 * activity, preventing Robolectric's native graphics renderer from returning blank frames.
 */
class NativeGraphicsRule : TestWatcher() {
    @Suppress("ExplicitGarbageCollectionCall")
    override fun starting(description: Description) {
        System.gc()
    }
}
