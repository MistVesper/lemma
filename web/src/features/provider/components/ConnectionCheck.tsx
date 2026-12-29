import CheckIcon from "lucide-react/icons/check";
import XIcon from "lucide-react/icons/x";
import { useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import { toFailure } from "@/rpc/errors";
import { FailureLine } from "@/store/failure-notice";
import { SettingsField } from "@/ui/composites/SettingsField";
import { Button } from "@/ui/primitives/button";
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
} from "@/ui/primitives/select";

type CheckResult =
    | { status: "checking" }
    | { status: "passed" }
    | { status: "failed"; failure: ClientFailure };

type CheckStatus = CheckResult["status"] | "idle";

/**
 * The connection a check runs against; a result stays visible only while it
 * matches.
 */
export interface ConnectionTarget {
    apiKey: string;
    baseUrl: string;
    apiPath: string;
}

type Snapshot = ConnectionTarget & { model: string };

type CheckedResult = CheckResult & { snapshot: Snapshot };

interface ConnectionCheckProps {
    models: string[];
    /**
     * Identifies the connection being checked; a result stays visible only
     * while it matches.
     */
    target: ConnectionTarget;
    disabled: boolean;
    /**
     * Saves pending edits; resolves the connection to check, or null when the
     * engine refused them.
     */
    onPrepare: () => Promise<ConnectionTarget | null>;
    /**
     * Resolves once the model answered; a failed check rejects with its
     * failure.
     */
    onCheck: (model: string) => Promise<void>;
}

const STATUS_TONES = {
    idle: "default",
    checking: "default",
    passed: "success",
    failed: "destructive",
} satisfies Record<CheckStatus, "default" | "success" | "destructive">;

const STATUS_ICONS: Partial<Record<CheckStatus, ReactNode>> = {
    passed: <CheckIcon />,
    failed: <XIcon />,
};

const matchesSnapshot = (
    snapshot: Snapshot,
    target: ConnectionTarget,
    model: string | undefined,
): boolean =>
    snapshot.apiKey === target.apiKey &&
    snapshot.baseUrl === target.baseUrl &&
    snapshot.apiPath === target.apiPath &&
    snapshot.model === model;

/** Settings row that sends a test request for one model through the connection. */
export function ConnectionCheck({
    models,
    target,
    disabled,
    onPrepare,
    onCheck,
}: ConnectionCheckProps) {
    const { t } = useTranslation();
    const [picked, setPicked] = useState<string | null>(null);
    const [preparing, setPreparing] = useState(false);
    const [result, setResult] = useState<CheckedResult | null>(null);
    const model =
        picked !== null && models.includes(picked) ? picked : models.at(0);
    const current =
        result !== null && matchesSnapshot(result.snapshot, target, model)
            ? result
            : null;
    const status = current?.status ?? "idle";
    const runnable = model !== undefined && !disabled;

    const check = async (checked: string) => {
        setPreparing(true);
        const connection = await onPrepare();
        setPreparing(false);
        if (connection === null) {
            return;
        }
        const snapshot = { ...connection, model: checked };
        setResult({ snapshot, status: "checking" });
        let next: CheckResult | null;
        try {
            await onCheck(checked);
            next = { status: "passed" };
        } catch (e) {
            const failure = toFailure(e);
            next = failure === undefined ? null : { status: "failed", failure };
        }
        setResult((r) => {
            if (r?.snapshot !== snapshot) {
                return r;
            }
            return next === null ? null : { snapshot, ...next };
        });
    };

    return (
        <SettingsField
            label={t("provider.check")}
            htmlFor="provider-check-model"
            description={
                status === "passed" ? t("provider.checkPassed") : undefined
            }
            error={
                current?.status === "failed" ? (
                    <FailureLine
                        failure={current.failure}
                        t={t}
                    />
                ) : undefined
            }
        >
            <Select
                value={model ?? null}
                onValueChange={(value) => setPicked(value)}
                disabled={models.length === 0}
            >
                <SelectTrigger
                    id="provider-check-model"
                    className="min-w-0 flex-1"
                >
                    <SelectValue placeholder={t("provider.checkNoModels")} />
                </SelectTrigger>
                <SelectContent>
                    {models.map((m) => (
                        <SelectItem
                            key={m}
                            value={m}
                        >
                            {m}
                        </SelectItem>
                    ))}
                </SelectContent>
            </Select>
            <Button
                type="button"
                variant="outline"
                tone={STATUS_TONES[status]}
                loading={preparing || status === "checking"}
                disabled={!runnable}
                onClick={runnable ? () => void check(model) : undefined}
            >
                {STATUS_ICONS[status]}
                {t("provider.checkAction")}
            </Button>
        </SettingsField>
    );
}
