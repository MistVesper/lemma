package io.github.mistvesper.lemma.i18n

import io.github.mistvesper.lemma.R
import io.github.mistvesper.lemma.client.violation
import io.github.mistvesper.lemma.core.Field
import io.github.mistvesper.lemma.core.FieldRule

/** The rule text, the field text, and the violation they describe, once per field. */
internal val VIOLATION_CASES =
    listOf(
        Triple(
            R.string.failure_rule_required,
            R.string.failure_field_provider_identifier,
            violation(Field.ProviderIdentifier, FieldRule.REQUIRED),
        ),
        Triple(
            R.string.failure_rule_malformed,
            R.string.failure_field_provider_base_url,
            violation(Field.ProviderBaseUrl, FieldRule.MALFORMED),
        ),
        Triple(
            R.string.failure_rule_malformed,
            R.string.failure_field_provider_api_format,
            violation(Field.ProviderApiFormat, FieldRule.MALFORMED),
        ),
        Triple(
            R.string.failure_rule_out_of_range,
            R.string.failure_field_model_param,
            violation(Field.ModelParam(0, "temperature"), FieldRule.OUT_OF_RANGE),
        ),
        Triple(
            R.string.failure_rule_taken,
            R.string.failure_field_model_id,
            violation(Field.ModelId(0), FieldRule.TAKEN),
        ),
        Triple(
            R.string.failure_rule_required,
            R.string.failure_field_model_context_window,
            violation(Field.ModelContextWindow(0), FieldRule.REQUIRED),
        ),
        Triple(
            R.string.failure_rule_required,
            R.string.failure_field_session_title,
            violation(Field.SessionTitle, FieldRule.REQUIRED),
        ),
        Triple(
            R.string.failure_rule_required,
            R.string.failure_field_message_content,
            violation(Field.MessageContent, FieldRule.REQUIRED),
        ),
        Triple(
            R.string.failure_rule_required,
            R.string.failure_field_model,
            violation(Field.Model, FieldRule.REQUIRED),
        ),
        Triple(
            R.string.failure_rule_out_of_range,
            R.string.failure_field_workspace_name,
            violation(Field.WorkspaceName, FieldRule.OUT_OF_RANGE),
        ),
        Triple(
            R.string.failure_rule_malformed,
            R.string.failure_field_environment_shell,
            violation(Field.EnvironmentShell, FieldRule.MALFORMED),
        ),
        Triple(
            R.string.failure_rule_malformed,
            R.string.failure_field_environment_path,
            violation(Field.EnvironmentPath(0), FieldRule.MALFORMED),
        ),
        Triple(
            R.string.failure_rule_taken,
            R.string.failure_field_environment_variable_key,
            violation(Field.EnvironmentVariableKey(0), FieldRule.TAKEN),
        ),
        Triple(
            R.string.failure_rule_malformed,
            R.string.failure_field_environment_variable_value,
            violation(Field.EnvironmentVariableValue(0), FieldRule.MALFORMED),
        ),
    )
