import type { MessageEntry } from "../i18n/message-entry.ts";
import type { Journey } from "./check-journeys.ts";
import { CLIENTS } from "./feature-catalog.ts";
import type { Client, Feature, FeatureStatus } from "./feature-catalog.ts";
import { FEATURE_GROUPS } from "./feature-group.ts";
import { MATRIX_TEXT } from "./matrix-text.ts";
import type { MatrixLanguage, MatrixText } from "./matrix-text.ts";

const ISSUE_URL = "https://github.com/MistVesper/lemma/issues";
const NONE = "—";

export interface MatrixSources {
    features: readonly Feature[];
    journeys: readonly Journey[];
    entries: readonly MessageEntry[];
}

/** The capability matrix page of the feature catalog in `language`. */
export function renderMatrix(
    { features, journeys, entries }: MatrixSources,
    language: MatrixLanguage,
): string {
    const text = MATRIX_TEXT[language];
    return [
        ...text.intro,
        "",
        `## ${text.overview}`,
        "",
        ...table(
            text.overviewHeader,
            CLIENTS.map((client) =>
                overviewCells(client, features, journeys, text),
            ),
        ),
        "",
        `## ${text.gaps}`,
        "",
        ...table(text.gapHeader, gapRows(features, entries, text)),
        ...groupSections(features, journeys, language),
        "",
    ].join("\n");
}

function overviewCells(
    client: Client,
    features: readonly Feature[],
    journeys: readonly Journey[],
    text: MatrixText,
): string[] {
    const count = (kind: FeatureStatus["kind"]) =>
        features.filter(({ status }) => status[client].kind === kind).length;
    const verified = features.filter(
        ({ id }) => journeyCount(journeys, id, client) > 0,
    ).length;
    const supported = count("yes");
    return [
        text.clients[client],
        String(supported),
        String(count("gap")),
        String(count("na")),
        `${verified} / ${supported}`,
    ];
}

function gapRows(
    features: readonly Feature[],
    entries: readonly MessageEntry[],
    text: MatrixText,
): string[][] {
    const stringIssues = entries.flatMap(({ attribution }) =>
        attribution?.kind === "gap" ? [attribution.issue] : [],
    );
    const featureIssues = features.flatMap(({ status }) =>
        CLIENTS.flatMap((client) => {
            const current = status[client];
            return current.kind === "gap" ? [current.issue] : [];
        }),
    );
    const issues = [...new Set([...featureIssues, ...stringIssues])].toSorted(
        (a, b) => a - b,
    );
    return issues.map((issue) => {
        const clients = CLIENTS.filter((client) =>
            features.some((feature) => lacks(feature, client, issue)),
        );
        const blocked = features.filter((feature) =>
            CLIENTS.some((client) => lacks(feature, client, issue)),
        );
        return [
            issueLink(issue),
            listed(
                clients.map((client) => text.clients[client]),
                text,
            ),
            listed(
                blocked.map(({ id }) => code(id)),
                text,
            ),
            String(stringIssues.filter((each) => each === issue).length),
        ];
    });
}

function lacks({ status }: Feature, client: Client, issue: number): boolean {
    const current = status[client];
    return current.kind === "gap" && current.issue === issue;
}

function groupSections(
    features: readonly Feature[],
    journeys: readonly Journey[],
    language: MatrixLanguage,
): string[] {
    const lines: string[] = [];
    for (const { id, title } of FEATURE_GROUPS) {
        const rows = features
            .filter(({ group }) => group === id)
            .map((feature) => featureCells(feature, journeys, language));
        if (rows.length > 0) {
            lines.push(
                "",
                `## ${title[language]}`,
                "",
                ...table(MATRIX_TEXT[language].featureHeader, rows),
            );
        }
    }
    return lines;
}

function featureCells(
    feature: Feature,
    journeys: readonly Journey[],
    language: MatrixLanguage,
): string[] {
    const text = MATRIX_TEXT[language];
    const { id, title, zh, uses, status } = feature;
    const counts = CLIENTS.flatMap((client) => {
        const count = journeyCount(journeys, id, client);
        return count === 0 ? [] : [`${text.clients[client]} ${count}`];
    });
    return [
        code(id),
        language === "en" ? title : zh,
        listed(uses.map(code), text),
        ...CLIENTS.map((client) => statusCell(status[client], text)),
        counts.length === 0 ? NONE : counts.join(" · "),
    ];
}

function statusCell(status: FeatureStatus, text: MatrixText): string {
    switch (status.kind) {
        case "yes":
            return text.yes;
        case "gap":
            return `${text.gap} ${issueLink(status.issue)}`;
        case "na":
            return text.na;
    }
}

function journeyCount(
    journeys: readonly Journey[],
    id: string,
    client: Client,
): number {
    return journeys.filter(
        (journey) =>
            journey.client === client && journey.featureIds.includes(id),
    ).length;
}

function issueLink(issue: number): string {
    return `[#${issue}](${ISSUE_URL}/${issue})`;
}

function code(value: string): string {
    return `\`${value}\``;
}

function listed(items: readonly string[], text: MatrixText): string {
    return items.length === 0 ? NONE : items.join(text.separator);
}

function table(
    header: readonly string[],
    rows: readonly (readonly string[])[],
): string[] {
    return [header, header.map(() => "---"), ...rows].map((cells) => {
        const escaped = cells.map((cell) =>
            cell.replaceAll("|", String.raw`\|`),
        );
        return `| ${escaped.join(" | ")} |`;
    });
}
