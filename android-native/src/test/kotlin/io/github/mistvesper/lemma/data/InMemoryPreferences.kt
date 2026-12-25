package io.github.mistvesper.lemma.data

import android.content.SharedPreferences
import java.lang.reflect.Proxy

/** Empty preferences kept in memory; every call other than reading and writing strings fails. */
internal fun inMemoryPreferences(): SharedPreferences = InMemoryPreferences()

private class InMemoryPreferences : SharedPreferences by unsupported() {
    private val values = mutableMapOf<String, String?>()

    override fun getString(key: String, defValue: String?): String? = values[key] ?: defValue

    override fun edit(): SharedPreferences.Editor = Editor()

    private inner class Editor : SharedPreferences.Editor by unsupported() {
        private val edits = mutableMapOf<String, String?>()

        override fun putString(key: String, value: String?): SharedPreferences.Editor = apply {
            edits[key] = value
        }

        override fun apply() = values.putAll(edits)
    }
}

private inline fun <reified T : Any> unsupported(): T =
    Proxy.newProxyInstance(T::class.java.classLoader, arrayOf(T::class.java)) { _, method, _ ->
        throw UnsupportedOperationException(method.name)
    } as T
