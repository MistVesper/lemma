/**
 * Framed request field path: the parents stay muted and shorten first, and the
 * last segment, with any value it takes, stands out.
 */
export function WirePath({ path }: { path: string }) {
    const valueAt = path.indexOf(": ");
    const field = valueAt === -1 ? path : path.slice(0, valueAt);
    const leafAt = field.lastIndexOf(".") + 1;
    return (
        <code
            data-slot="wire-path"
            title={path}
            className="inline-flex h-5 max-w-full min-w-0 items-center rounded-sm border border-outline px-1.5 font-mono text-caption font-normal whitespace-nowrap"
        >
            {leafAt > 0 && (
                <span className="min-w-0 truncate text-text-tertiary">
                    {path.slice(0, leafAt)}
                </span>
            )}
            <span className="max-w-full shrink-0 truncate text-text">
                {path.slice(leafAt)}
            </span>
        </code>
    );
}
