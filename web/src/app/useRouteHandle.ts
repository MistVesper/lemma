import { useMatches } from "react-router";

import { mergeRouteHandles } from "./route-handle";
import type { RouteHandle } from "./route-handle";

/**
 * The facts the matched routes declare in their `handle`; a deeper route
 * overrides a shallower one.
 */
export function useRouteHandle(): RouteHandle {
    return mergeRouteHandles(useMatches().map((match) => match.handle));
}
