import { useSearchParams } from "react-router";

import { ProviderPanel } from "@/features/provider/components/ProviderPanel";

import { PROVIDER_PARAM } from "../route-paths";

/** The AI provider settings page, opening the provider its URL names. */
export function ProvidersPage() {
    const [params] = useSearchParams();
    return <ProviderPanel initialSelectedId={params.get(PROVIDER_PARAM)} />;
}
