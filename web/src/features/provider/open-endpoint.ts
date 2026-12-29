import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";

import { API_FORMATS } from "./api-format";

/** The API format the user opened on a provider. */
export interface FormatSelection {
    providerId: string;
    apiFormat: ApiFormat;
    /** Whether the user just added this format. */
    entering: boolean;
}

/**
 * The endpoint of `apiFormat` among the canonically ordered `endpoints`. Once
 * that one is removed, its left neighbor opens, or the first endpoint if it had
 * none, which is also the one a provider opens with.
 */
export function openEndpoint(
    endpoints: readonly ProviderEndpoint[],
    apiFormat: ApiFormat | undefined,
): ProviderEndpoint | undefined {
    const position =
        apiFormat === undefined ? -1 : API_FORMATS.indexOf(apiFormat);
    return (
        endpoints.findLast(
            (endpoint) => API_FORMATS.indexOf(endpoint.apiFormat) <= position,
        ) ?? endpoints.at(0)
    );
}
