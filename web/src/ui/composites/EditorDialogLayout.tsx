import XIcon from "lucide-react/icons/x";
import type { ReactNode } from "react";

import { Button } from "@/ui/primitives/button";
import {
    DialogClose,
    DialogDescription,
    DialogTitle,
} from "@/ui/primitives/dialog";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@/ui/primitives/tabs";

interface EditorDialogTab {
    value: string;
    label: string;
    /** Number of entries behind the tab. */
    count?: number | undefined;
    content: ReactNode;
}

interface EditorDialogLayoutProps {
    icon: ReactNode;
    title: string;
    /** Code identifier of the edited item. */
    identifier: string;
    /** Follows the identifier after a middle dot. */
    note: string;
    closeLabel: string;
    defaultTab: string;
    tabs: readonly EditorDialogTab[];
    /** Buttons at the end of the bottom band. */
    footer: ReactNode;
}

/**
 * Content of an `xl` dialog that edits one item: a header with its identity,
 * the tabs, and a close button, then the open tab, which scrolls on its own,
 * and a footer.
 */
export function EditorDialogLayout({
    icon,
    title,
    identifier,
    note,
    closeLabel,
    defaultTab,
    tabs,
    footer,
}: EditorDialogLayoutProps) {
    return (
        <Tabs
            defaultValue={defaultTab}
            className="grid min-h-0 min-w-0 grid-rows-[auto_minmax(0,1fr)_auto]"
        >
            <div className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-3 border-b border-border py-3 pr-4 pl-6 sm:grid-cols-[minmax(0,1fr)_auto_auto]">
                <div className="flex min-w-0 items-center gap-3">
                    {icon}
                    <div className="min-w-0">
                        <DialogTitle className="truncate">{title}</DialogTitle>
                        <DialogDescription className="flex min-w-0 text-caption">
                            <code
                                title={identifier}
                                className="truncate font-mono"
                            >
                                {identifier}
                            </code>
                            <span className="shrink-0 whitespace-pre">
                                {" · "}
                                {note}
                            </span>
                        </DialogDescription>
                    </div>
                </div>
                <TabsList className="max-sm:col-span-2 max-sm:row-start-2 max-sm:justify-self-start">
                    {tabs.map(({ value, label, count }) => (
                        <TabsTab
                            key={value}
                            value={value}
                        >
                            {label}
                            {count !== undefined && (
                                <span className="font-normal text-text-secondary tabular-nums">
                                    {count}
                                </span>
                            )}
                        </TabsTab>
                    ))}
                </TabsList>
                <DialogClose
                    render={
                        <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label={closeLabel}
                        />
                    }
                >
                    <XIcon />
                </DialogClose>
            </div>
            {tabs.map(({ value, content }) => (
                <TabsPanel
                    key={value}
                    value={value}
                    className="row-start-2 grid min-h-0 min-w-0"
                >
                    {content}
                </TabsPanel>
            ))}
            <div className="row-start-3 flex justify-end gap-2 border-t border-border py-3 pr-4 pl-6">
                {footer}
            </div>
        </Tabs>
    );
}
