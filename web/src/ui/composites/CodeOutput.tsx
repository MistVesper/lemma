import { cn } from "@/ui/lib/cn";
import { ScrollArea } from "@/ui/primitives/scroll-area";

/**
 * Plain monospace output in a bordered block; long lines wrap. `compact` caps
 * the block at 160px and scrolls the rest, `full` shows everything.
 */
export function CodeOutput({
    size,
    tone,
    children,
}: {
    size: "compact" | "full";
    tone: "default" | "danger";
    children: string;
}) {
    return (
        <ScrollArea
            fade={false}
            data-slot="code-output"
            className={cn(
                "rounded-md border border-border bg-fill text-left",
                size === "compact" && "max-h-40",
            )}
        >
            <pre
                className={cn(
                    "font-mono wrap-anywhere whitespace-pre-wrap",
                    size === "compact" ? "p-2 text-caption" : "p-4 text-small",
                    tone === "danger" ? "text-danger" : "text-text",
                )}
            >
                {children}
            </pre>
        </ScrollArea>
    );
}
