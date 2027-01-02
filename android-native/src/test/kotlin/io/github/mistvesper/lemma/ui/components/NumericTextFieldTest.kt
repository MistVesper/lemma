package io.github.mistvesper.lemma.ui.components

import kotlin.test.Test
import kotlin.test.assertEquals

class NumericTextFieldTest {

    @Test
    fun onlyTheCharactersOfANumberAreKept() {
        assertEquals("4096", numericCharacters("4,096 tokens", signed = false, decimal = false))
        assertEquals("12", numericCharacters("-1.2", signed = false, decimal = false))
        assertEquals("-12", numericCharacters("--1-2", signed = true, decimal = false))
        assertEquals("-0.75", numericCharacters("-0.7.5", signed = true, decimal = true))
        assertEquals("", numericCharacters("abc", signed = true, decimal = true))
    }
}
