import { useState } from "react";
import { useTranslation } from "react-i18next";

import { AnchoredPicker } from "@/ui/composites/AnchoredPicker";
import type { AnchoredPickerItem } from "@/ui/composites/AnchoredPicker";
import { PickerTrigger } from "@/ui/composites/PickerTrigger";

import { directoriesLabel } from "../directories-label";
import { lastPathSegment } from "../path-segment";
import { useNewSessionDirectories } from "../useSessionDirectories";
import { useShownPath } from "../useWorkspaces";
import { DirectoryDialog } from "./DirectoryDialog";

/**
 * Directories of the new session: a popover that binds and unbinds recent
 * directories, whose order stays fixed while it is open, and a dialog that
 * browses the engine's host for others.
 */
export function SessionDirectoryPicker() {
    const { t } = useTranslation();
    const { directories, recentDirectories, selectDirectories } =
        useNewSessionDirectories();
    const shownPath = useShownPath();
    const [open, setOpen] = useState(false);
    const [browsing, setBrowsing] = useState(false);
    const [choices, setChoices] = useState<string[]>([]);

    const items: AnchoredPickerItem[] = [
        {
            id: "__default__",
            label: t("sidebar.defaultWorkspace"),
            selected: directories.length === 0,
            onSelect: () => selectDirectories([]),
        },
        ...choices.map((directory) => {
            const selected = directories.includes(directory);
            return {
                id: directory,
                label: lastPathSegment(directory),
                sublabel: shownPath(directory),
                mono: true,
                selected,
                onSelect: () =>
                    selectDirectories(
                        selected
                            ? directories.filter((kept) => kept !== directory)
                            : [...directories, directory],
                    ),
            };
        }),
    ];

    return (
        <>
            <AnchoredPicker
                open={open}
                onOpenChange={(nextOpen) => {
                    if (nextOpen) {
                        setChoices([
                            ...new Set([...directories, ...recentDirectories]),
                        ]);
                    }
                    setOpen(nextOpen);
                }}
                multiple
                searchPlaceholder={t("session.filterDirectories")}
                emptyText={t("session.noMatchingDirectories")}
                groups={[{ id: "directories", items }]}
                footerAction={{
                    label: t("session.chooseOtherDirectory"),
                    onSelect: () => setBrowsing(true),
                }}
                trigger={
                    <PickerTrigger
                        label={directoriesLabel(directories, t)}
                        chevron
                    />
                }
            />
            {browsing && (
                <DirectoryDialog
                    directories={directories}
                    editable
                    saving={false}
                    onSave={(next) => {
                        selectDirectories(next);
                        setBrowsing(false);
                    }}
                    onClose={() => setBrowsing(false)}
                />
            )}
        </>
    );
}
