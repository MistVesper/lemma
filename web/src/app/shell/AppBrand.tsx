import { useTranslation } from "react-i18next";

import { Wordmark } from "@/ui";

/** Sidebar brand lockup rendering the localized application wordmark. */
export function AppBrand() {
    const { t } = useTranslation();
    return <Wordmark label={t("common.appName")} />;
}
