import type { Journey } from "./check-journeys.ts";
import { CLIENTS } from "./feature-catalog.ts";
import { isRecordingOf } from "./read-recordings.ts";
import type { Recording } from "./read-recordings.ts";

/**
 * A Markdown table of the journeys of every client with a recording, and the
 * clients without one.
 */
export function renderJourneysSummary(
    journeys: readonly Journey[],
    recordings: readonly Recording[],
): string {
    const recorded = new Set(recordings.map(({ client }) => client));
    const missing = CLIENTS.filter((client) => !recorded.has(client));
    const rows = journeys
        .filter(({ client }) => recorded.has(client))
        .map((journey) => {
            const recording = recordings.find((each) =>
                isRecordingOf(each, journey),
            );
            const result =
                recording === undefined
                    ? "not recorded | —"
                    : `${recording.steps.length} | ${(recording.durationMs / 1000).toFixed(1)} s`;
            const title = journey.name
                .replaceAll(/@feature:\S+\s*/gu, "")
                .replaceAll("|", String.raw`\|`);
            const features = journey.featureIds.map((id) => `\`${id}\``);
            return `| ${journey.client} | ${title} | ${features.join(", ")} | ${result} |`;
        });
    return [
        "## Client journeys",
        "",
        "| Client | Journey | Features | Steps | Duration |",
        "| --- | --- | --- | --- | --- |",
        ...rows,
        ...(missing.length === 0
            ? []
            : [
                  "",
                  `Clients without a recorded journey: ${missing.join(", ")}`,
              ]),
    ].join("\n");
}
