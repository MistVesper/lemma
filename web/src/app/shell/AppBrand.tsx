import { Wordmark } from "@lemma/ui";
import { useTranslation } from "react-i18next";

/** Sidebar brand lockup rendering the localized application wordmark. */
export function AppBrand() {
    const { t } = useTranslation();
    return <Wordmark label={t("common.appName")} />;
}
