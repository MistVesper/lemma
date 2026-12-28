import fs from "node:fs";
import path from "node:path";

import type {
    JourneyManifest,
    JourneyStep,
} from "../../e2e/harness/journey-manifest.ts";
import { ROOT_DIR } from "../shared/repository.ts";
import { isRecord } from "../shared/type-guards.ts";
import type { Journey } from "./check-journeys.ts";
import { CLIENTS } from "./feature-catalog.ts";

const RECORDINGS_DIR = "tmp/reports/journeys";
const PNG_SIGNATURE = Buffer.from("89504e470d0a1a0a", "hex");

export interface RecordedStep extends JourneyStep {
    frame: Frame;
}

export interface Frame {
    /** Size in pixels. */
    width: number;
    height: number;
    /** The PNG file in Base64. */
    data: string;
}

/** A recorded journey with the frames of its steps. */
export interface Recording extends JourneyManifest {
    steps: RecordedStep[];
    recordedAt: Date;
}

/**
 * The recordings under `tmp/reports/journeys/` of the journeys that still
 * exist; the record of a renamed or removed journey is left out.
 */
export function readRecordings(journeys: readonly Journey[]): Recording[] {
    return CLIENTS.flatMap((client) => {
        const directory = path.join(ROOT_DIR, RECORDINGS_DIR, client);
        if (!fs.existsSync(directory)) {
            return [];
        }
        return fs
            .readdirSync(directory)
            .filter((name) => name.endsWith(".json"))
            .map((name) => readRecording(directory, name))
            .filter((recording) =>
                journeys.some((journey) => isRecordingOf(recording, journey)),
            );
    });
}

export function isRecordingOf(
    { client, file, title }: JourneyManifest,
    journey: Journey,
): boolean {
    return (
        client === journey.client &&
        file === journey.file &&
        title === journey.name
    );
}

/** The size and Base64 text of a PNG file; throws for any other content. */
export function parseFrame(png: Buffer): Frame {
    if (!png.subarray(0, PNG_SIGNATURE.length).equals(PNG_SIGNATURE)) {
        throw new Error("not a PNG file");
    }
    return {
        width: png.readUInt32BE(16),
        height: png.readUInt32BE(20),
        data: png.toString("base64"),
    };
}

function readRecording(directory: string, name: string): Recording {
    const file = path.join(directory, name);
    const manifest: unknown = JSON.parse(fs.readFileSync(file, "utf8"));
    if (!isManifest(manifest)) {
        throw new TypeError(`${file} is not a journey manifest`);
    }
    const steps = manifest.steps.map((step) => {
        const png = fs.readFileSync(path.join(directory, step.screenshotFile));
        return Object.assign(step, { frame: parseFrame(png) });
    });
    return { ...manifest, steps, recordedAt: fs.statSync(file).mtime };
}

/** Whether `value` has the shape the TypeScript and Kotlin recorders share. */
export function isManifest(value: unknown): value is JourneyManifest {
    return (
        isRecord(value) &&
        CLIENTS.some((client) => client === value["client"]) &&
        typeof value["file"] === "string" &&
        typeof value["title"] === "string" &&
        isListOf(value["featureIds"], (id) => typeof id === "string") &&
        typeof value["durationMs"] === "number" &&
        isListOf(value["steps"], isStep)
    );
}

function isStep(value: unknown): boolean {
    return (
        isRecord(value) &&
        typeof value["index"] === "number" &&
        typeof value["key"] === "string" &&
        typeof value["label"] === "string" &&
        typeof value["screenshotFile"] === "string" &&
        isRecord(value["viewport"]) &&
        typeof value["viewport"]["width"] === "number" &&
        typeof value["viewport"]["height"] === "number" &&
        isListOf(value["requestsCaptured"], isRequestSummary)
    );
}

function isRequestSummary(value: unknown): boolean {
    return (
        isRecord(value) &&
        typeof value["model"] === "string" &&
        typeof value["stream"] === "boolean" &&
        typeof value["lastUserText"] === "string"
    );
}

function isListOf(value: unknown, isItem: (item: unknown) => boolean): boolean {
    return Array.isArray(value) && value.every(isItem);
}
