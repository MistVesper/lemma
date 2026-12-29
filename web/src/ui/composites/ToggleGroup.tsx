import { Toggle } from "@base-ui/react/toggle";
import { ToggleGroup as ToggleGroupPrimitive } from "@base-ui/react/toggle-group";

/**
 * Pills of which exactly one is pressed; pressing it again keeps it pressed.
 * Arrow keys move focus between the pills.
 */
function ToggleGroup<Value extends string>({
    "aria-label": ariaLabel,
    items,
    value,
    onValueChange,
}: {
    "aria-label": string;
    items: readonly { value: Value; label: string }[];
    value: Value;
    onValueChange: (value: Value) => void;
}) {
    return (
        <ToggleGroupPrimitive
            aria-label={ariaLabel}
            data-slot="toggle-group"
            value={[value]}
            onValueChange={([next]) => {
                if (next !== undefined) {
                    onValueChange(next);
                }
            }}
            className="flex flex-wrap items-center gap-2"
        >
            {items.map((item) => (
                <Toggle
                    key={item.value}
                    value={item.value}
                    data-slot="toggle-group-item"
                    className="h-6 cursor-pointer rounded-full border border-transparent px-2.5 text-caption text-text-secondary transition-colors duration-fast ease-enter hover:bg-hover hover:text-text focus-visible:bg-hover focus-visible:text-text focus-visible:outline-hidden active:bg-selected data-pressed:border-outline data-pressed:bg-selected data-pressed:font-medium data-pressed:text-text motion-reduce:transition-none contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid"
                >
                    {item.label}
                </Toggle>
            ))}
        </ToggleGroupPrimitive>
    );
}

export { ToggleGroup };
