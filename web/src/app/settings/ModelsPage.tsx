import { useNavigate } from "react-router";

import { ModelsPanel } from "@/features/provider/components/ModelsPanel";

import { paths } from "../route-paths";

/** The models settings page, linking empty states to provider settings. */
export function ModelsPage() {
    const navigate = useNavigate();
    return (
        <ModelsPanel
            onOpenProviders={() => {
                void navigate(paths.settingsPage("providers"));
            }}
        />
    );
}
