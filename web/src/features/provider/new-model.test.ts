import { expect, it } from "vitest";

import { newModel } from "./new-model";

it.each([
    [
        "openai",
        {
            case: "openaiChat",
            value: {
                tools: true,
                streamIncludeUsage: true,
                stream: { defaultValue: true },
            },
        },
    ],
    [
        "openai_responses",
        {
            case: "openaiResponses",
            value: {
                tools: true,
                stream: { defaultValue: true },
                store: { defaultValue: false },
            },
        },
    ],
    [
        "anthropic",
        {
            case: "anthropic",
            value: {
                tools: true,
                stream: { defaultValue: true },
                maxTokens: { max: 32768, defaultValue: 32768 },
            },
        },
    ],
    [
        "gemini",
        {
            case: "gemini",
            value: {
                tools: true,
                stream: { defaultValue: true },
                store: { defaultValue: false },
            },
        },
    ],
] as const)(
    "creates an enabled streaming %s model with tool calling",
    (apiFormat, features) => {
        expect(newModel("m1", apiFormat)).toMatchObject({
            id: "m1",
            name: "m1",
            enabled: true,
            contextWindow: undefined,
            vendor: "",
            releaseDate: "",
            features,
        });
    },
);
