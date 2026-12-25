package io.github.mistvesper.lemma.i18n

import androidx.compose.ui.test.junit4.v2.createComposeRule
import io.github.mistvesper.lemma.client.fieldFailure
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule
import kotlin.test.Test
import kotlin.test.assertEquals
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "zh")
class UiTextTest {

    @get:Rule val compose = createComposeRule()

    @Test
    fun aLatinFieldNameIsSetApartFromTheChineseRuleAfterIt() {
        val failure =
            fieldFailure(
                listOf(
                    violation(Field.ProviderIdentifier, FieldRule.REQUIRED),
                    violation(Field.ModelId(0), FieldRule.TAKEN),
                    violation(Field.EnvironmentShell, FieldRule.MALFORMED),
                )
            )
        var shown = ""

        compose.setContent { shown = failureText(failure).text() }

        compose.runOnIdle { assertEquals("服务商 ID 不能为空\n模型 ID 已被占用\n终端格式不正确", shown) }
    }
}
