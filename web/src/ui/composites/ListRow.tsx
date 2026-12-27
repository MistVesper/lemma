import type { ComponentProps, ReactNode } from "react";

import { ListRowContent } from "@/ui/primitives/list-row";

type ListRowControl =
    | {
          /** Makes the row a button. */
          onClick: () => void;
          render?: undefined;
      }
    | {
          onClick?: undefined;
          /** Element of the row's own control, such as a label. */
          render?: ComponentProps<typeof ListRowContent>["render"];
      };

type ListRowProps = ListRowControl & {
    leading?: ReactNode;
    title: ReactNode;
    meta?: ReactNode;
    /** Buttons outside the row's own control, shown on hover or focus. */
    actions?: ReactNode;
    active?: boolean | undefined;
};

/**
 * Borderless list row: `leading`, `title`, and `meta` inside the row's own
 * control, then `actions` beside it. `active` marks the current row.
 */
export function ListRow({
    leading,
    title,
    meta,
    actions,
    active,
    onClick,
    render,
}: ListRowProps) {
    return (
        <div
            data-slot="list-row"
            className="group/list-row flex w-full min-w-0 items-center rounded-md transition-colors duration-fast ease-enter hover:bg-hover has-disabled:hover:bg-transparent has-data-popup-open:bg-hover has-data-active:bg-selected has-[[data-slot=list-row-content]:active]:bg-selected has-[[data-slot=list-row-content]:focus-visible]:bg-hover motion-reduce:transition-none"
        >
            <ListRowContent
                active={active}
                render={
                    onClick === undefined
                        ? render
                        : (props) => (
                              <button
                                  type="button"
                                  {...props}
                                  onClick={onClick}
                              />
                          )
                }
            >
                {leading !== undefined && (
                    <span className="flex shrink-0 items-center">
                        {leading}
                    </span>
                )}
                <span className="min-w-0 flex-1 truncate text-text">
                    {title}
                </span>
                {meta !== undefined && (
                    <span className="flex shrink-0 items-center gap-2 text-caption text-text-tertiary tabular-nums">
                        {meta}
                    </span>
                )}
            </ListRowContent>
            {actions !== undefined && (
                <div
                    data-slot="list-row-actions"
                    className="flex shrink-0 items-center gap-1 pr-1 opacity-0 transition-opacity duration-fast ease-enter group-hover/list-row:opacity-100 group-has-focus-visible/list-row:opacity-100 group-has-data-popup-open/list-row:opacity-100 motion-reduce:transition-none pointer-coarse:opacity-100 [&>button]:hover:bg-selected [&>button]:focus-visible:bg-selected"
                >
                    {actions}
                </div>
            )}
        </div>
    );
}
