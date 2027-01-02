/** One value of a request parameter with its name. */
export interface WireOption<Value extends string | boolean> {
    value: Value;
    /** The value as requests carry it. */
    wire: string;
    label: string;
}

/**
 * The name of a wire value before the value itself, which stands alone when the
 * two differ only in case.
 */
export function WireOptionLabel({
    label,
    wire,
}: Pick<WireOption<string>, "label" | "wire">) {
    if (label.toLowerCase() === wire.toLowerCase()) {
        return <span className="truncate font-mono">{wire}</span>;
    }
    return (
        <span className="flex min-w-0 items-baseline gap-1.5">
            <span className="shrink-0">{label}</span>{" "}
            <span className="truncate font-mono text-caption text-text-secondary">
                {wire}
            </span>
        </span>
    );
}
