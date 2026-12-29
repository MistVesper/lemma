import type { TreeRow } from "@/gen/surface/TreeRow";
import { cn } from "@/ui/lib/cn";

/** Branch lines and node mark of a session tree row, 16px per level. */
export function TreeRowRail({ row }: { row: TreeRow }) {
    const rails = row.rails.map((segment, depth) => ({
        key: `${row.id}-${depth}`,
        segment,
    }));
    return (
        <span
            aria-hidden="true"
            className="flex shrink-0 self-stretch"
        >
            {rails.map(({ key, segment }) => (
                <span
                    key={key}
                    className="relative w-4 shrink-0 self-stretch"
                >
                    {segment !== "empty" && (
                        <span className="absolute inset-y-0 left-1/2 w-px -translate-x-1/2 bg-border" />
                    )}
                    {segment === "tee" && (
                        <span className="absolute top-1/2 right-0 left-1/2 h-px -translate-y-1/2 bg-border" />
                    )}
                </span>
            ))}
            <span className="relative flex w-4 shrink-0 items-center justify-center self-stretch">
                {row.hasTopSpine && (
                    <span
                        className={cn(
                            "absolute top-0 bottom-1/2 left-1/2 w-px -translate-x-1/2",
                            row.onPath ? "bg-brand" : "bg-border",
                        )}
                    />
                )}
                {!row.isLeaf && (
                    <span
                        className={cn(
                            "absolute top-1/2 bottom-0 left-1/2 w-px -translate-x-1/2",
                            row.onPath ? "bg-brand" : "bg-border",
                        )}
                    />
                )}
                {row.isLeaf ? (
                    <span className="relative z-10 size-1.75 bg-completion" />
                ) : (
                    <span
                        className={cn(
                            "relative z-10 size-1.5 rounded-full",
                            row.onPath ? "bg-brand" : "bg-text-tertiary",
                        )}
                    />
                )}
            </span>
        </span>
    );
}
