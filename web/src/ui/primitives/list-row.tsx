import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";

import { cn } from "@/ui/lib/cn";

/**
 * The control of a list row, drawn as the element `render` picks; `active`
 * marks the current row.
 */
function ListRowContent({
    className,
    render,
    active = false,
    ...props
}: useRender.ComponentProps<"div"> & { active?: boolean | undefined }) {
    return useRender({
        defaultTagName: "div",
        props: mergeProps<"div">(
            {
                "aria-current": active ? "true" : undefined,
                className: cn(
                    "flex min-h-8 min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1 text-left text-small font-normal focus-visible:outline-hidden contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid forced-colors:focus-visible:-outline-offset-2 data-active:font-medium",
                    className,
                ),
            },
            props,
        ),
        render,
        state: { slot: "list-row-content", active },
    });
}

export { ListRowContent };
