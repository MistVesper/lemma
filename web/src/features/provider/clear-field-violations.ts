import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { FieldViolation } from "@/gen/wire/FieldViolation";

/**
 * `failure` without its violations of `field`, for a form whose user edits that
 * field; undefined once no violation is left.
 */
export function clearFieldViolations(
    failure: ClientFailure | undefined,
    field: FieldViolation["field"],
): ClientFailure | undefined {
    if (failure?.case !== "answered") {
        return failure;
    }
    const { reason } = failure.value;
    if (typeof reason === "string" || reason.invalid_fields.length === 0) {
        return failure;
    }
    const remaining = reason.invalid_fields.filter(
        (violation) => violation.field !== field,
    );
    return remaining.length === 0
        ? undefined
        : {
              case: "answered",
              value: {
                  ...failure.value,
                  reason: { invalid_fields: remaining },
              },
          };
}
