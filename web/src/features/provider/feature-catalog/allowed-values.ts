import type { EnumChoices } from "./feature-spec";

interface ChoiceDeclaration {
    allowed: number[];
    choices: EnumChoices;
}

/** The wire values of a bool feature, paired with their values. */
export const BOOL_CHOICES = [
    [true, "true"],
    [false, "false"],
] as const;

/**
 * The wire values a choice feature accepts; an empty declaration accepts every
 * choice.
 */
export function allowedValues(config: ChoiceDeclaration): number[] {
    return config.allowed.length > 0
        ? config.allowed
        : config.choices.map(([choice]) => choice);
}

/** The catalog choices a choice feature accepts, in catalog order. */
export function allowedChoices(config: ChoiceDeclaration): EnumChoices {
    const allowed = allowedValues(config);
    return config.choices.filter(([value]) => allowed.includes(value));
}

/** `value` while `allowed` still holds it, else unset. */
export function keepAllowed(
    value: number | undefined,
    allowed: readonly number[],
): number | undefined {
    return value !== undefined && allowed.includes(value) ? value : undefined;
}
