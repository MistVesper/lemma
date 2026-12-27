import type {
    FocusEventHandler,
    KeyboardEventHandler,
    ReactNode,
    Ref,
} from "react";

interface TreeItemProps {
    itemRef: Ref<HTMLDivElement>;
    /** Depth in the tree, from 1. */
    level: number;
    selected: boolean;
    expanded: boolean | undefined;
    /** Whether this is the one row that Tab reaches. */
    active: boolean;
    leading: ReactNode;
    /** Content of the row's button. */
    children: ReactNode;
    /** Field beside the button while the row is edited. */
    field?: ReactNode;
    /** Button at the end of the row, shown on hover or keyboard focus. */
    action?: ReactNode;
    onSelect: () => void;
    onFocus: FocusEventHandler<HTMLDivElement>;
    /** Keys pressed on the row itself, without those of `field` and `action`. */
    onRowKeyDown: KeyboardEventHandler<HTMLDivElement>;
}

/** One row of a `role="tree"` container with roving focus. */
export function TreeItem({
    itemRef,
    level,
    selected,
    expanded,
    active,
    leading,
    children,
    field,
    action,
    onSelect,
    onFocus,
    onRowKeyDown,
}: TreeItemProps) {
    return (
        <div
            ref={itemRef}
            role="treeitem"
            aria-selected={selected}
            aria-level={level}
            aria-expanded={expanded}
            tabIndex={active ? 0 : -1}
            data-slot="tree-item"
            data-active={active ? "" : undefined}
            onFocus={onFocus}
            onKeyDown={(event) => {
                if (event.target === event.currentTarget) {
                    onRowKeyDown(event);
                }
            }}
            className="group/tree-item flex min-h-8 items-center gap-2 rounded-md px-2 transition-colors duration-fast ease-enter hover:bg-hover focus-visible:outline-hidden has-[[data-slot=tree-item-content]:active]:bg-selected motion-reduce:transition-none contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid forced-colors:focus-visible:-outline-offset-2 data-active:bg-hover"
        >
            {leading}
            <button
                type="button"
                tabIndex={-1}
                data-slot="tree-item-content"
                onClick={onSelect}
                className="flex min-w-0 flex-1 cursor-pointer items-center gap-2 rounded-sm py-1 text-left text-small outline-none"
            >
                {children}
            </button>
            {field}
            {action !== undefined && (
                <span className="flex shrink-0 opacity-0 transition-opacity duration-fast ease-enter group-hover/tree-item:opacity-100 group-focus-visible/tree-item:opacity-100 group-has-focus-visible/tree-item:opacity-100 motion-reduce:transition-none pointer-coarse:opacity-100 [&>button]:hover:bg-selected [&>button]:focus-visible:bg-selected">
                    {action}
                </span>
            )}
        </div>
    );
}
