import ChevronDownIcon from "lucide-react/icons/chevron-down";
import ChevronUpIcon from "lucide-react/icons/chevron-up";
import { useState } from "react";
import type { DragEvent } from "react";
import { useTranslation } from "react-i18next";

import type { WebFunction } from "@/gen/wire/WebFunction";
import type { WebProvider } from "@/gen/wire/WebProvider";
import { IconButton } from "@/ui/composites/IconButton";
import { SettingsRow } from "@/ui/composites/SettingsField";
import { TruncatedText } from "@/ui/composites/TruncatedText";
import { cn } from "@/ui/lib/cn";

import { isWebProviderActive } from "../store";

interface WebProviderOrderProps {
    fn: WebFunction;
    providers: WebProvider[];
    onReorder: (ids: string[]) => void;
}

/** Reorderable web backend list supporting drag-and-drop and step buttons. */
export function WebProviderOrder({
    fn,
    providers,
    onReorder,
}: WebProviderOrderProps) {
    const { t } = useTranslation();
    const [draggedId, setDraggedId] = useState<string | null>(null);
    const [dropTargetId, setDropTargetId] = useState<string | null>(null);
    const dragType =
        fn === "search"
            ? "application/x-lemma-web-search"
            : "application/x-lemma-web-fetch";
    const ids = providers.map((provider) => provider.id);

    const rows: {
        provider: WebProvider;
        active: boolean;
        rank: number | null;
    }[] = [];
    let activeCount = 0;
    for (const provider of providers) {
        const active = isWebProviderActive(provider);
        if (active) {
            activeCount += 1;
        }
        rows.push({ provider, active, rank: active ? activeCount : null });
    }

    const resetDrag = () => {
        setDraggedId(null);
        setDropTargetId(null);
    };

    const handleDragStart = (event: DragEvent<HTMLDivElement>, id: string) => {
        setDraggedId(id);
        setDropTargetId(null);
        event.dataTransfer.effectAllowed = "move";
        event.dataTransfer.setData(dragType, id);
    };

    const handleDragOver = (
        event: DragEvent<HTMLDivElement>,
        targetId: string,
    ) => {
        if (draggedId === null || draggedId === targetId) {
            return;
        }
        event.preventDefault();
        if (dropTargetId !== targetId) {
            setDropTargetId(targetId);
        }
    };

    const handleDragLeave = (targetId: string) => {
        if (dropTargetId === targetId) {
            setDropTargetId(null);
        }
    };

    const handleDrop = (
        event: DragEvent<HTMLDivElement>,
        targetIndex: number,
        targetId: string,
    ) => {
        if (draggedId === null) {
            return;
        }
        event.preventDefault();
        const sourceId = draggedId;
        resetDrag();
        if (sourceId === targetId) {
            return;
        }
        const fromIndex = ids.indexOf(sourceId);
        if (fromIndex === -1) {
            return;
        }
        onReorder(moveItem(ids, fromIndex, targetIndex));
    };

    return (
        <>
            {rows.map(({ provider, active, rank }, index) => (
                <div
                    key={provider.id}
                    data-slot="web-order-row"
                    data-provider={provider.kind}
                    draggable
                    onDragStart={(event) => handleDragStart(event, provider.id)}
                    onDragOver={(event) => handleDragOver(event, provider.id)}
                    onDragLeave={() => handleDragLeave(provider.id)}
                    onDrop={(event) => handleDrop(event, index, provider.id)}
                    onDragEnd={resetDrag}
                    className="cursor-grab pointer-coarse:cursor-default"
                >
                    <SettingsRow
                        highlighted={dropTargetId === provider.id}
                        label={
                            <span className="flex min-w-0 items-baseline gap-2">
                                <span className="w-5 shrink-0 text-center font-mono text-caption font-normal text-text-tertiary tabular-nums">
                                    {rank ?? "–"}
                                </span>
                                <span
                                    className={cn(
                                        "min-w-0",
                                        !active && "text-text-tertiary",
                                    )}
                                >
                                    <TruncatedText>
                                        {provider.name}
                                    </TruncatedText>
                                </span>
                                {!active && (
                                    <span className="shrink-0 text-caption font-normal text-text-tertiary">
                                        {t("provider.statusDisabled")}
                                    </span>
                                )}
                            </span>
                        }
                    >
                        <MoveButton
                            direction="up"
                            label={t("provider.webMoveUp", {
                                name: provider.name,
                            })}
                            disabled={index === 0}
                            onClick={() =>
                                onReorder(moveItem(ids, index, index - 1))
                            }
                        />
                        <MoveButton
                            direction="down"
                            label={t("provider.webMoveDown", {
                                name: provider.name,
                            })}
                            disabled={index === rows.length - 1}
                            onClick={() =>
                                onReorder(moveItem(ids, index, index + 1))
                            }
                        />
                    </SettingsRow>
                </div>
            ))}
        </>
    );
}

function moveItem(ids: string[], fromIndex: number, toIndex: number): string[] {
    const next = [...ids];
    const moved = next.splice(fromIndex, 1);
    next.splice(toIndex, 0, ...moved);
    return next;
}

interface MoveButtonProps {
    direction: "up" | "down";
    label: string;
    disabled: boolean;
    onClick: () => void;
}

function MoveButton({ direction, label, disabled, onClick }: MoveButtonProps) {
    return (
        <IconButton
            label={label}
            disabled={disabled}
            onClick={onClick}
        >
            {direction === "up" ? <ChevronUpIcon /> : <ChevronDownIcon />}
        </IconButton>
    );
}
