package io.github.mistvesper.lemma.ui.agent

import kotlin.test.Test
import kotlin.test.assertEquals

class SessionSheetTest {

    @Test
    fun roundTripsAllSessionSheetVariantsIncludingRequestParams() {
        val cases =
            listOf(
                SessionSheet.None to "",
                SessionSheet.ModelPicker to "model",
                SessionSheet.Tree to "tree",
                SessionSheet.Usage to "usage",
                SessionSheet.Directories to "directories",
                SessionSheet.RequestParams to "params",
                SessionSheet.Step("s1") to "step:s1",
                SessionSheet.Code("m1", 2) to "code:2:m1",
            )
        cases.forEach { (sheet, encoded) ->
            assertEquals(encoded, encodeSessionSheet(sheet))
            assertEquals(sheet, decodeSessionSheet(encoded))
        }
        assertEquals(SessionSheet.None, decodeSessionSheet("unknown"))
    }
}
