import { useTranslation } from "react-i18next";

import { FailureNotice } from "@/store/failure-notice";
import {
    Button,
    Empty,
    EmptyContent,
    EmptyDescription,
    SettingsPage,
    Skeleton,
} from "@/ui";

import { useEnvironment } from "../useEnvironment";
import { EnvironmentForm } from "./EnvironmentForm";

/** The settings page of the environment that the agent's commands run in. */
export function EnvironmentPanel() {
    const { t } = useTranslation();
    const { environment, loadState, refresh, update } = useEnvironment();

    return (
        <SettingsPage
            title={t("settings.environment")}
            description={t("environment.description")}
        >
            {loadState.status === "loading" && (
                <output
                    aria-label={t("common.loading")}
                    className="flex flex-col gap-4"
                >
                    <Skeleton className="h-32 w-full" />
                    <Skeleton className="h-32 w-full" />
                </output>
            )}
            {loadState.status === "error" && (
                <Empty>
                    <EmptyDescription>
                        <FailureNotice
                            cause={loadState.error}
                            t={t}
                        />
                    </EmptyDescription>
                    <EmptyContent>
                        <Button
                            type="button"
                            variant="outline"
                            onClick={() => void refresh()}
                        >
                            {t("common.retry")}
                        </Button>
                    </EmptyContent>
                </Empty>
            )}
            {loadState.status === "ready" && (
                <EnvironmentForm
                    environment={environment}
                    onSave={update}
                />
            )}
        </SettingsPage>
    );
}
