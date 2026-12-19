use lemma_proto::lemma::v1::FieldViolation;
use lemma_proto::lemma::v1::field_violation::{Field, Rule};

/// The violation of `field` under `rule` outside a model row.
pub(crate) fn violation(field: Field, rule: Rule) -> FieldViolation {
    FieldViolation {
        field: field.into(),
        rule: rule.into(),
        ..Default::default()
    }
}

/// The violation of `field` under `rule` on the model row at `model_index`;
/// `param_key` names the parameter for a parameter violation and is empty otherwise.
pub(crate) fn model_violation(
    field: Field,
    rule: Rule,
    model_index: u32,
    param_key: &str,
) -> FieldViolation {
    FieldViolation {
        field: field.into(),
        rule: rule.into(),
        model_index: Some(model_index),
        param_key: param_key.to_owned(),
        ..Default::default()
    }
}
