import type { Theme, ThemeName } from "../design-token/read-theme.ts";
import { atlasPage } from "./atlas-page.ts";
import type { Journey } from "./check-journeys.ts";
import { CLIENTS } from "./feature-catalog.ts";
import type { Client, Feature, FeatureStatus } from "./feature-catalog.ts";
import { FEATURE_GROUPS } from "./feature-group.ts";
import type { RecordedStep, Recording } from "./read-recordings.ts";

const CLIENT_NAMES: Record<Client, string> = {
    web: "Web",
    desktop: "Desktop",
    android: "Android",
};
const NOT_RUN = "Not run in this local pass";

export interface AtlasSources {
    features: readonly Feature[];
    journeys: readonly Journey[];
    recordings: readonly Recording[];
    themes: Record<ThemeName, Theme>;
    generatedAt: Date;
}

/**
 * The journey atlas as one HTML page: the frames of every feature with a
 * journey, aligned by step key across the clients, and the features that lack a
 * journey or a client.
 */
export function renderJourneysAtlas(sources: AtlasSources): string {
    const { features, journeys } = sources;
    const covered = features.filter(({ id }) =>
        journeys.some(({ featureIds }) => featureIds.includes(id)),
    );
    return atlasPage(
        sources.themes,
        [
            summaryHeader(sources),
            "<h2>Feature filmstrips</h2>",
            ...covered.map((feature) => filmstrip(feature, sources)),
            backlog(features, journeys),
        ].join("\n"),
    );
}

/**
 * The step keys of `recordings` in journey order. A key only a later recording
 * has follows the key that precedes it there.
 */
export function alignStepKeys(
    recordings: readonly Pick<Recording, "steps">[],
): string[] {
    const keys: string[] = [];
    for (const { steps } of recordings) {
        let position = 0;
        for (const { key } of steps) {
            const known = keys.indexOf(key);
            if (known === -1) {
                keys.splice(position, 0, key);
                position += 1;
            } else {
                position = known + 1;
            }
        }
    }
    return keys;
}

function summaryHeader({
    features,
    journeys,
    recordings,
    generatedAt,
}: AtlasSources): string {
    const rows = CLIENTS.map((client) => {
        const supported = features.filter(
            ({ status }) => status[client].kind === "yes",
        ).length;
        const own = journeys.filter((journey) => journey.client === client);
        const verified = features.filter(({ id }) =>
            own.some(({ featureIds }) => featureIds.includes(id)),
        ).length;
        const recorded = recordings.filter((each) => each.client === client);
        const latest = Math.max(
            ...recorded.map(({ recordedAt }) => recordedAt.getTime()),
        );
        const capture =
            recorded.length === 0
                ? NOT_RUN
                : `${recorded.length} of ${own.length} journeys, last at ${timestamp(new Date(latest))}`;
        return `<tr><td>${CLIENT_NAMES[client]}</td><td>${supported}</td><td>${verified}</td><td>${capture}</td></tr>`;
    });
    return `<h1>Lemma journey atlas</h1>
<p class="muted">${features.length} catalog features · generated at ${timestamp(generatedAt)}</p>
<table>
<thead><tr><th>Client</th><th>Supported features</th><th>Journey-verified features</th><th>Current capture</th></tr></thead>
<tbody>${rows.join("")}</tbody>
</table>`;
}

function filmstrip(
    feature: Feature,
    { journeys, recordings }: AtlasSources,
): string {
    const { id, title, zh, uses, status } = feature;
    const own = recordings.filter(({ featureIds }) => featureIds.includes(id));
    const rows = alignStepKeys(own).map((key) =>
        [
            `<div class="key"><code>${escapeHtml(key)}</code></div>`,
            ...CLIENTS.map((client) => {
                const cards = own
                    .filter((recording) => recording.client === client)
                    .flatMap((recording) =>
                        recording.steps
                            .filter((step) => step.key === key)
                            .map((step) => stepCard(step, recording)),
                    );
                const content =
                    cards.length > 0
                        ? cards.join("")
                        : `<div class="empty">${emptyReason(feature, client, journeys, recordings)}</div>`;
                return `<div class="cell">${content}</div>`;
            }),
        ].join("\n"),
    );
    return `<section class="feature" id="${escapeHtml(id)}">
<h3><code>${escapeHtml(id)}</code> ${escapeHtml(title)} · <span lang="zh">${escapeHtml(zh)}</span></h3>
<div class="badges">${uses.map((use) => `<span class="badge"><code>${escapeHtml(use)}</code></span>`).join("")}</div>
<div class="badges">${CLIENTS.map((client) => `<span class="badge ${status[client].kind}">${CLIENT_NAMES[client]}: ${statusText(status[client])}</span>`).join("")}</div>
${rows.length === 0 ? `<p class="empty">No journey of this feature is recorded</p>` : `<div class="strip">${CLIENTS.map((client) => `<div class="column">${CLIENT_NAMES[client]}</div>`).join("")}${rows.join("\n")}</div>`}
</section>`;
}

/** Why the row of a step has no frame of `client`. */
function emptyReason(
    { id, status }: Feature,
    client: Client,
    journeys: readonly Journey[],
    recordings: readonly Recording[],
): string {
    if (status[client].kind !== "yes") {
        return statusText(status[client]);
    }
    if (
        !journeys.some(
            (journey) =>
                journey.client === client && journey.featureIds.includes(id),
        )
    ) {
        return "No journey for this feature";
    }
    const recorded = recordings.filter((each) => each.client === client);
    if (recorded.length === 0) {
        return NOT_RUN;
    }
    return recorded.some(({ featureIds }) => featureIds.includes(id))
        ? "The journey has no such step"
        : "The journey is not recorded: it failed or did not run";
}

function stepCard(
    { label, viewport, requestsCaptured, frame }: RecordedStep,
    { client, title }: Recording,
): string {
    const size = `${viewport.width} × ${viewport.height}`;
    const requests = requestsCaptured.map(
        ({ model, stream, lastUserText }) =>
            `<dl><dt>model</dt><dd>${escapeHtml(model)}</dd><dt>stream</dt><dd>${stream}</dd><dt>user</dt><dd>${escapeHtml(lastUserText)}</dd></dl>`,
    );
    const summary =
        requests.length === 0
            ? `<p class="label muted">No vendor request</p>`
            : `<details><summary>Vendor requests: ${requests.length}</summary>${requests.join("")}</details>`;
    return `<article class="card" title="${escapeHtml(title)}">
<button class="frame" type="button" aria-label="Enlarge the frame"><img src="data:image/png;base64,${frame.data}" width="${frame.width}" height="${frame.height}" alt="${escapeHtml(`${CLIENT_NAMES[client]}: ${label}`)}"></button>
<p class="label">${escapeHtml(label)}<br><span class="muted">${size}</span></p>
${summary}
</article>`;
}

function backlog(
    features: readonly Feature[],
    journeys: readonly Journey[],
): string {
    const journeyCount = (id: string) =>
        journeys.filter(({ featureIds }) => featureIds.includes(id)).length;
    const open = features.filter(
        ({ id, status }) =>
            journeyCount(id) === 0 ||
            CLIENTS.some((client) => status[client].kind === "gap"),
    );
    const groups = FEATURE_GROUPS.flatMap(({ id: group, title }) => {
        const rows = open
            .filter((feature) => feature.group === group)
            .map(
                ({ id, title: name, zh, status }) =>
                    `<tr><td><code>${escapeHtml(id)}</code></td><td>${escapeHtml(name)}<br><span class="muted" lang="zh">${escapeHtml(zh)}</span></td>${CLIENTS.map((client) => `<td>${statusText(status[client])}</td>`).join("")}<td>${journeyCount(id)}</td></tr>`,
            );
        return rows.length === 0
            ? []
            : [
                  `<h4>${escapeHtml(title.en)} · <span lang="zh">${title.zh}</span></h4>
<table>
<thead><tr><th>Feature</th><th>Capability</th>${CLIENTS.map((client) => `<th>${CLIENT_NAMES[client]}</th>`).join("")}<th>Journeys</th></tr></thead>
<tbody>${rows.join("")}</tbody>
</table>`,
              ];
    });
    return `<h2>Coverage backlog and open gaps</h2>
<p class="muted">${open.length} of ${features.length} features lack a journey or a client.</p>
${groups.join("\n")}`;
}

function statusText(status: FeatureStatus): string {
    switch (status.kind) {
        case "yes":
            return "Yes";
        case "gap":
            return `Gap #${status.issue}`;
        case "na":
            return `N/A: ${escapeHtml(status.reason)}`;
    }
}

function timestamp(date: Date): string {
    return `${date.toISOString().slice(0, 16).replace("T", " ")} UTC`;
}

function escapeHtml(text: string): string {
    return text
        .replaceAll("&", "&amp;")
        .replaceAll("<", "&lt;")
        .replaceAll(">", "&gt;")
        .replaceAll('"', "&quot;");
}
