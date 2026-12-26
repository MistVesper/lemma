package io.github.mistvesper.lemma.theme

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.font.createFontFamilyResolver
import io.github.mistvesper.lemma.R
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class LemmaMonoTest {

    private val context = RuntimeEnvironment.getApplication()

    private fun Typeface.widthOf(text: String): Float =
        Paint().also { it.typeface = this }.apply { textSize = 100f }.measureText(text)

    @Test
    fun bothBundledFilesLoadAsFixedWidthTypefaces() {
        for (font in listOf(R.font.maple_mono_regular, R.font.maple_mono_semibold)) {
            val typeface = context.resources.getFont(font)
            assertEquals(typeface.widthOf("iiii"), typeface.widthOf("WWWW"))
        }
    }

    @Test
    fun theFamilyResolvesItsWeightsToTheBundledFiles() {
        val resolver = createFontFamilyResolver(context)

        for (weight in listOf(FontWeight.Normal, FontWeight.SemiBold)) {
            val typeface = resolver.resolve(LemmaMonoFontFamily, weight).value as Typeface
            assertEquals(typeface.widthOf("iiii"), typeface.widthOf("WWWW"))
        }
    }
}
