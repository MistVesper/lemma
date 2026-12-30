import { useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import { FailureLine } from "@/store/failure-notice";
import { ListRow } from "@/ui/composites/ListRow";
import { SearchInput } from "@/ui/composites/SearchInput";
import { Button } from "@/ui/primitives/button";
import { Checkbox } from "@/ui/primitives/checkbox";
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from "@/ui/primitives/dialog";
import { FieldError } from "@/ui/primitives/field";
import { Label } from "@/ui/primitives/label";
import { ScrollArea } from "@/ui/primitives/scroll-area";

import type { FetchFlow } from "../useModelAdditions";

interface FetchModelsDialogProps {
    flow: FetchFlow;
    existing: string[];
    /** Why the last save of the models failed. */
    saveFailure: ClientFailure | undefined;
    onClose: () => void;
    onAdd: (models: string[]) => void;
}

/**
 * Dialog listing fetched upstream models for the user to pick which ones join
 * the list.
 */
export function FetchModelsDialog({
    flow,
    existing,
    saveFailure,
    onClose,
    onAdd,
}: FetchModelsDialogProps) {
    const { t } = useTranslation();
    return (
        <Dialog
            open={flow.case === "picking" && flow.open}
            onOpenChange={() => {
                onClose();
            }}
        >
            <DialogContent
                size="lg"
                closeLabel={t("common.close")}
            >
                <DialogHeader>
                    <DialogTitle>{t("provider.pickModelsTitle")}</DialogTitle>
                </DialogHeader>
                {flow.case === "picking" && (
                    <RemoteModelPicker
                        key={flow.version}
                        remote={flow.remote}
                        existing={existing}
                        pending={flow.adding}
                        failure={
                            flow.refusal === undefined ? undefined : (
                                <AddFailure
                                    failure={
                                        flow.refusal.failure ?? saveFailure
                                    }
                                />
                            )
                        }
                        onAdd={onAdd}
                    />
                )}
            </DialogContent>
        </Dialog>
    );
}

function AddFailure({ failure }: { failure: ClientFailure | undefined }) {
    const { t } = useTranslation();
    return (
        <FieldError>
            {failure === undefined ? (
                t("common.saveFailed")
            ) : (
                <FailureLine
                    failure={failure}
                    t={t}
                />
            )}
        </FieldError>
    );
}

interface RemoteModelPickerProps {
    remote: string[];
    existing: string[];
    pending: boolean;
    /** Why the picks were not added. */
    failure: ReactNode | undefined;
    onAdd: (models: string[]) => void;
}

function RemoteModelPicker({
    remote,
    existing,
    pending,
    failure,
    onAdd,
}: RemoteModelPickerProps) {
    const { t } = useTranslation();
    const [query, setQuery] = useState("");
    const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
    const added = new Set(existing);
    const q = query.trim().toLowerCase();
    const visible =
        q === "" ? remote : remote.filter((m) => m.toLowerCase().includes(q));
    const selectable = visible.filter((m) => !added.has(m));
    const submitted = remote.filter((m) => picked.has(m) && !added.has(m));
    const allPicked =
        selectable.length > 0 && selectable.every((m) => picked.has(m));
    const somePicked = selectable.some((m) => picked.has(m));

    const toggle = (model: string, on: boolean) => {
        setPicked((prev) => {
            const next = new Set(prev);
            if (on) {
                next.add(model);
            } else {
                next.delete(model);
            }
            return next;
        });
    };

    const toggleAll = (on: boolean) => {
        setPicked((prev) => {
            const next = new Set(prev);
            for (const m of selectable) {
                if (on) {
                    next.add(m);
                } else {
                    next.delete(m);
                }
            }
            return next;
        });
    };

    return (
        <>
            <SearchInput
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                aria-label={t("provider.modelSearchPlaceholder")}
                placeholder={t("provider.modelSearchPlaceholder")}
            />
            <label className="flex items-center gap-2 px-2 text-small text-text-secondary">
                <Checkbox
                    checked={allPicked}
                    indeterminate={somePicked && !allPicked}
                    disabled={selectable.length === 0}
                    onCheckedChange={(on) => toggleAll(on)}
                />
                {t("provider.selectAll")}
            </label>
            <ScrollArea
                fade
                className="-mx-1 max-h-80"
            >
                {visible.length > 0 ? (
                    visible.map((model) => {
                        const isAdded = added.has(model);
                        return (
                            <ListRow
                                key={model}
                                render={<Label />}
                                leading={
                                    <Checkbox
                                        checked={isAdded || picked.has(model)}
                                        disabled={isAdded}
                                        onCheckedChange={(on) =>
                                            toggle(model, on)
                                        }
                                    />
                                }
                                title={model}
                                meta={
                                    isAdded
                                        ? t("provider.modelAdded")
                                        : undefined
                                }
                            />
                        );
                    })
                ) : (
                    <p className="px-3 py-6 text-center text-small text-text-secondary">
                        {t("provider.noModels")}
                    </p>
                )}
            </ScrollArea>
            {pending && (
                <output className="text-small text-text-secondary">
                    {t("provider.loadingModelMetadata")}
                </output>
            )}
            {failure}
            <DialogFooter>
                <DialogClose render={<Button variant="outline" />}>
                    {t("common.cancel")}
                </DialogClose>
                <Button
                    type="button"
                    loading={pending}
                    disabled={submitted.length === 0}
                    onClick={() => onAdd(submitted)}
                >
                    {t("provider.addPicked", { count: submitted.length })}
                </Button>
            </DialogFooter>
        </>
    );
}
