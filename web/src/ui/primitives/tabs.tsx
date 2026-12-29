import { Tabs as TabsPrimitive } from "@base-ui/react/tabs";

import { cn } from "@/ui/lib/cn";

const revealTab = (tab: HTMLElement | null) =>
    tab?.scrollIntoView({ block: "nearest", inline: "nearest" });

function Tabs({ ...props }: TabsPrimitive.Root.Props) {
    return (
        <TabsPrimitive.Root
            data-slot="tabs"
            {...props}
        />
    );
}

/**
 * Pill track whose raised pill slides to the active tab; it scrolls sideways
 * once its tabs do not fit.
 */
function TabsList({ className, children, ...props }: TabsPrimitive.List.Props) {
    return (
        <TabsPrimitive.List
            data-slot="tabs-list"
            className={cn(
                "relative no-scrollbar inline-flex max-w-full min-w-0 items-center gap-0.5 overflow-x-auto rounded-lg bg-fill p-0.75",
                className,
            )}
            {...props}
        >
            {children}
            <TabsPrimitive.Indicator
                data-slot="tabs-indicator"
                className="pointer-events-none absolute inset-y-0.75 left-0 z-0 w-(--active-tab-width) translate-x-(--active-tab-left) rounded-md border border-border bg-surface shadow-raised transition-[translate,width] duration-base ease-enter data-[activation-direction=none]:transition-none motion-reduce:transition-none"
            />
        </TabsPrimitive.List>
    );
}

/**
 * One tab of a `TabsList`. `entering` scrolls a tab that was just added into
 * view and fades its content in; the tab box itself stays untransformed,
 * because the pill is measured from it.
 */
function TabsTab({
    className,
    entering = false,
    children,
    ...props
}: TabsPrimitive.Tab.Props & { entering?: boolean | undefined }) {
    return (
        <TabsPrimitive.Tab
            ref={entering ? revealTab : undefined}
            data-slot="tabs-tab"
            data-entering={entering ? "" : undefined}
            className={cn(
                "group/tabs-tab relative z-1 inline-flex h-7.5 shrink-0 cursor-pointer items-center rounded-md px-3 text-small font-medium whitespace-nowrap text-text-secondary transition-colors duration-fast ease-enter select-none hover:text-text focus-visible:text-text focus-visible:outline-hidden motion-reduce:transition-none contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid forced-colors:focus-visible:-outline-offset-2 data-active:text-text",
                className,
            )}
            {...props}
        >
            <span className="inline-flex items-center gap-1.5 group-data-entering/tabs-tab:animate-tab-enter">
                {children}
            </span>
        </TabsPrimitive.Tab>
    );
}

/** Content of the active tab; its own controls are the tab stops. */
function TabsPanel({ className, ...props }: TabsPrimitive.Panel.Props) {
    return (
        <TabsPrimitive.Panel
            data-slot="tabs-panel"
            tabIndex={-1}
            className={cn("outline-none", className)}
            {...props}
        />
    );
}

export { Tabs, TabsList, TabsPanel, TabsTab };
