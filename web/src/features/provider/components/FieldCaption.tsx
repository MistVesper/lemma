/** Visible text of a field that carries the same accessible name itself. */
export function FieldCaption({ text }: { text: string }) {
    return (
        <span
            aria-hidden="true"
            className="text-caption whitespace-nowrap text-text-tertiary"
        >
            {text}
        </span>
    );
}
