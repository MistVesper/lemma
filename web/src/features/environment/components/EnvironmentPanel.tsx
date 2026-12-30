import { useTranslation } from "react-i18next";

import { FailureNotice } from "@/store/failure-notice";
import { LoadFailure } from "@/store/LoadFailure";
import { SettingsPage } from "@/ui/composites/SettingsPage";
import { Skeleton } from "@/ui/primitives/skeleton";

import { useEnvironment } from "../store";
import { EnvironmentForm } from "./EnvironmentForm";

/** The settings page of the environment that the agent's commands run in. */
export function EnvironmentPanel() {
    const { t } = useTranslation();
    const { data, refresh } = useEnvironment();

    return (
        <SettingsPage
            title={t("settings.environment")}
            description={t("environment.description")}
        >
            {data.status === "loading" && (
                <output
                    aria-label={t("common.loading")}
                    className="flex flex-col gap-4"
                >
                    <Skeleton className="h-32 w-full" />
                    <Skeleton className="h-32 w-full" />
                </output>
            )}
            {data.status === "error" && (
                <LoadFailure
                    layout="page"
                    onRetry={() => void refresh()}
                >
                    <FailureNotice
                        cause={data.error}
                        t={t}
                    />
                </LoadFailure>
            )}
            {data.status === "ready" && (
                <EnvironmentForm environment={data.value} />
            )}
        </SettingsPage>
    );
}
