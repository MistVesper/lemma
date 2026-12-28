/** One chat request the vendor received during a step. */
export interface RequestSummary {
    readonly model: string;
    readonly stream: boolean;
    readonly lastUserText: string;
}

/** The state of the client once a step has finished. */
export interface JourneyStep {
    /** Position in the journey, starting at 1. */
    readonly index: number;
    /** Slug the same step has in every client. */
    readonly key: string;
    readonly label: string;
    /** PNG file beside the manifest. */
    readonly screenshotFile: string;
    /** Size of the client's viewport, in CSS pixels or dp. */
    readonly viewport: { readonly width: number; readonly height: number };
    readonly requestsCaptured: readonly RequestSummary[];
}

/**
 * The record of one passed journey, stored in
 * `tmp/reports/journeys/<client>/<journey-slug>.json`. `JourneyRecorder.kt`
 * writes the same format for Android.
 */
export interface JourneyManifest {
    readonly client: "web" | "desktop" | "android";
    /** Test file, relative to the repository root. */
    readonly file: string;
    /** Test title in Playwright, name of the test function in Kotlin. */
    readonly title: string;
    readonly featureIds: readonly string[];
    /** Elapsed time of the test, including the start of the client. */
    readonly durationMs: number;
    readonly steps: readonly JourneyStep[];
}
