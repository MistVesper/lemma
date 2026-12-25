package io.github.mistvesper.lemma

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import io.github.mistvesper.lemma.theme.LemmaTheme
import io.github.mistvesper.lemma.ui.components.LemmaDialog
import io.github.mistvesper.lemma.ui.components.LemmaDropdownMenu
import java.util.Locale
import kotlin.test.AfterTest
import kotlin.test.Test
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class AppLocaleTest {

    @get:Rule val compose = createComposeRule()

    private val systemLocale = Locale.getDefault()

    @AfterTest
    fun restoreLocale() {
        Locale.setDefault(systemLocale)
    }

    private fun showInChinese(content: @Composable () -> Unit) {
        compose.setContent { LemmaTheme(darkTheme = false) { AppLocale("zh", content) } }
    }

    @Test
    fun aDialogShowsTheAppLanguage() {
        showInChinese {
            LemmaDialog("title", "dismiss", "confirm", onConfirm = {}, onDismiss = {}) {
                Text(stringResource(R.string.common_retry))
            }
        }

        compose.onNodeWithText("重试").assertIsDisplayed()
    }

    @Test
    fun aDropdownMenuShowsTheAppLanguage() {
        showInChinese {
            LemmaDropdownMenu(expanded = true, onDismiss = {}) {
                Text(stringResource(R.string.common_retry))
            }
        }

        compose.onNodeWithText("重试").assertIsDisplayed()
    }
}
