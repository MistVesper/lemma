import type { Feature } from "../features/feature-catalog.ts";
import type { MessageEntry } from "./message-entry.ts";

/** Open parity issues that no feature in the catalog has as its gap. */
const COPY_ONLY_ISSUES: readonly number[] = [];

/** Reports each `gap` in `entries` whose issue tracks no known parity gap. */
export function checkGaps(
    entries: readonly MessageEntry[],
    features: readonly Feature[],
): string[] {
    const tracked = new Set([
        ...COPY_ONLY_ISSUES,
        ...features.flatMap(({ status }) =>
            Object.values(status).flatMap((each) =>
                each.kind === "gap" ? [each.issue] : [],
            ),
        ),
    ]);
    return entries.flatMap(({ keyPath, attribution }) =>
        attribution?.kind === "gap" && !tracked.has(attribution.issue)
            ? [
                  `${keyPath.join(".")}: gap ${attribution.issue} is neither a gap in docs/features/features.yaml nor a copy-only parity issue`,
              ]
            : [],
    );
}
