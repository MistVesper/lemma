package io.github.mistvesper.lemma.ui.components

import android.view.View
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.unit.dp
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import io.github.mistvesper.lemma.theme.LemmaTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class AutoSavePageTest {

    @get:Rule val compose = createComposeRule()

    private class Harness {
        var hostView: View? = null
        var hostText by mutableStateOf("")
        var savedHost by mutableStateOf("")
        var secretText by mutableStateOf("")
        var savedSecret by mutableStateOf("")
        var saveCalls = 0
        var saveGate: CompletableDeferred<Unit>? = null

        val dirty: Boolean
            get() = hostText != savedHost || secretText != savedSecret

        fun createAutoSave(scope: CoroutineScope): AutoSave {
            lateinit var holder: AutoSave
            holder =
                AutoSave(
                    scope = scope,
                    drafts = { hostText to secretText },
                    hasDrafts = { dirty },
                    commitDrafts = {
                        if (dirty || holder.queue.isBusy) {
                            holder.queue.commit("settings") {
                                saveCalls++
                                saveGate?.await()
                                savedHost = hostText
                                savedSecret = secretText
                            }
                        }
                    },
                    dropDrafts = {
                        hostText = savedHost
                        secretText = savedSecret
                    },
                )
            return holder
        }
    }

    private fun showPage(harness: Harness) {
        compose.setContent {
            harness.hostView = LocalView.current
            val scope = rememberCoroutineScope()
            val autoSave = remember(scope) { harness.createAutoSave(scope) }
            LemmaTheme {
                AutoSavePage(title = "Settings", autoSave = autoSave, onBack = {}) {
                    Column(
                        modifier =
                            Modifier.fillMaxSize()
                                .verticalScroll(rememberScrollState())
                                .padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        Text(text = "Section header")
                        Column(
                            modifier = Modifier.commitOnFocusLeave(autoSave::commit),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            LemmaTextField(
                                value = harness.hostText,
                                onValueChange = { harness.hostText = it },
                                placeholder = "Host",
                                onDone = autoSave::commit,
                            )
                            LemmaPasswordField(
                                value = harness.secretText,
                                onValueChange = { harness.secretText = it },
                                placeholder = "Secret",
                                onDone = autoSave::commit,
                            )
                        }
                        Box(modifier = Modifier.fillMaxWidth().height(120.dp).testTag("blank"))
                        Spacer(modifier = Modifier.height(1000.dp))
                    }
                }
            }
        }
    }

    private fun dispatchImeBottom(harness: Harness, bottom: Int) {
        compose.runOnUiThread {
            val view = requireNotNull(harness.hostView)
            val target = (view.parent as? View) ?: view
            val insets =
                WindowInsetsCompat.Builder()
                    .setInsets(WindowInsetsCompat.Type.ime(), Insets.of(0, 0, 0, bottom))
                    .build()
            ViewCompat.dispatchApplyWindowInsets(target, insets)
        }
        compose.waitForIdle()
    }

    @Test
    fun imeDoneClearsFocusIssuesAtMostOneSaveAndShowsSaved() {
        val harness = Harness().apply { saveGate = CompletableDeferred() }
        showPage(harness)
        val textField = compose.onAllNodes(hasSetTextAction())[0]
        val passwordField = compose.onAllNodes(hasSetTextAction())[1]

        textField.performClick()
        textField.performTextInput("https://api.example.com")
        textField.assertIsFocused()
        textField.performImeAction()

        textField.assertIsNotFocused()
        assertEquals(1, harness.saveCalls)
        harness.saveGate?.complete(Unit)
        compose.waitForIdle()
        assertEquals(1, harness.saveCalls)
        assertEquals("https://api.example.com", harness.savedHost)
        compose.onNodeWithText("Saved").assertIsDisplayed()

        harness.saveGate = CompletableDeferred()
        passwordField.performClick()
        passwordField.performTextInput("sk-secret")
        passwordField.assertIsFocused()
        passwordField.performImeAction()

        passwordField.assertIsNotFocused()
        assertEquals(2, harness.saveCalls)
        harness.saveGate?.complete(Unit)
        compose.waitForIdle()
        assertEquals(2, harness.saveCalls)
        assertEquals("sk-secret", harness.savedSecret)
        compose.onNodeWithText("Saved").assertIsDisplayed()
    }

    @Test
    fun strictImeHideTransitionClearsFocusCommitsAndShowsSaved() {
        val harness = Harness()
        showPage(harness)
        val textField = compose.onAllNodes(hasSetTextAction())[0]

        textField.performClick()
        textField.performTextInput("https://ime.example.com")
        textField.assertIsFocused()
        assertEquals(0, harness.saveCalls)

        dispatchImeBottom(harness, 320)
        textField.assertIsFocused()
        assertEquals(0, harness.saveCalls)

        dispatchImeBottom(harness, 0)
        textField.assertIsNotFocused()
        assertEquals(1, harness.saveCalls)
        assertEquals("https://ime.example.com", harness.savedHost)
        compose.onNodeWithText("Saved").assertIsDisplayed()
    }

    @Test
    fun tappingOutsideLabelOrBlankSpaceClearsFocusCommitsAndShowsSaved() {
        val harness = Harness()
        showPage(harness)
        val textField = compose.onAllNodes(hasSetTextAction())[0]

        textField.performClick()
        textField.performTextInput("https://label.example.com")
        textField.assertIsFocused()

        compose.onNodeWithText("Section header").performClick()
        textField.assertIsNotFocused()
        assertEquals(1, harness.saveCalls)
        assertEquals("https://label.example.com", harness.savedHost)
        compose.onNodeWithText("Saved").assertIsDisplayed()

        textField.performClick()
        textField.performTextInput("/v1")
        textField.assertIsFocused()

        compose.onNodeWithTag("blank").performClick()
        textField.assertIsNotFocused()
        assertEquals(2, harness.saveCalls)
        assertEquals("https://label.example.com/v1", harness.savedHost)
        compose.onNodeWithText("Saved").assertIsDisplayed()
    }

    @Test
    fun closedKeyboardLongPressOnTextAndPasswordFieldsKeepsFocusAndAllowsPaste() {
        val harness = Harness()
        showPage(harness)
        val textField = compose.onAllNodes(hasSetTextAction())[0]
        val passwordField = compose.onAllNodes(hasSetTextAction())[1]

        dispatchImeBottom(harness, 0)
        textField.performTouchInput { longClick() }
        assertEquals(0, harness.saveCalls)

        textField.performClick()
        textField.assertIsFocused()
        textField.performTouchInput { longClick() }
        textField.assertIsFocused()
        assertEquals(0, harness.saveCalls)
        textField.performTextInput("https://pasted.example.com")
        textField.assertIsFocused()
        assertEquals(0, harness.saveCalls)

        passwordField.performClick()
        passwordField.assertIsFocused()
        passwordField.performTouchInput { longClick() }
        passwordField.assertIsFocused()
        assertEquals(0, harness.saveCalls)
        passwordField.performTextInput("sk-pasted")
        passwordField.assertIsFocused()
        assertEquals(0, harness.saveCalls)

        compose.onNodeWithTag("blank").performTouchInput { swipeUp() }
        passwordField.assertIsFocused()
        assertEquals(0, harness.saveCalls)
    }
}
