import type { Journey } from "./check-journeys.ts";
import { CLIENTS } from "./feature-catalog.ts";
import type { Client, Feature } from "./feature-catalog.ts";

export function renderReport(
    features: readonly Feature[],
    journeys: readonly Journey[],
): string {
    const journeyCount = (id: string, client: Client) =>
        journeys.filter(
            (journey) =>
                journey.client === client && journey.featureIds.includes(id),
        ).length;

    const summary = CLIENTS.map((client) => {
        const count = (kind: string) =>
            features.filter(({ status }) => status[client].kind === kind)
                .length;
        const covered = features.filter(
            ({ id }) => journeyCount(id, client) > 0,
        ).length;
        return row([client, count("yes"), count("gap"), count("na"), covered]);
    });
    const gaps = features.flatMap(({ id, title, status }) =>
        CLIENTS.flatMap((client) => {
            const current = status[client];
            return current.kind === "gap"
                ? [`- \`${id}\` on ${client}: #${current.issue} (${title})`]
                : [];
        }),
    );
    const statuses = features.map(({ id, title, status }) =>
        row([
            `\`${id}\``,
            title,
            ...CLIENTS.map((client) => {
                const current = status[client];
                if (current.kind === "gap") {
                    return `gap #${current.issue}`;
                }
                if (current.kind === "na") {
                    return `n/a: ${current.reason}`;
                }
                const count = journeyCount(id, client);
                return count === 0 ? "yes" : `yes, journeys: ${count}`;
            }),
        ]),
    );

    return [
        "# Feature report",
        "",
        `${features.length} features, ${gaps.length} open gaps, ${journeys.length} journeys`,
        "",
        "| Client | Yes | Gap | N/A | Features with a journey |",
        "| --- | --- | --- | --- | --- |",
        ...summary,
        "",
        "## Open gaps",
        "",
        ...(gaps.length > 0 ? gaps : ["None."]),
        "",
        "## Features",
        "",
        "| Feature | Title | Web | Desktop | Android |",
        "| --- | --- | --- | --- | --- |",
        ...statuses,
    ].join("\n");
}

function row(cells: readonly (string | number)[]): string {
    const escaped = cells.map((cell) =>
        String(cell).replaceAll("|", String.raw`\|`),
    );
    return `| ${escaped.join(" | ")} |`;
}
