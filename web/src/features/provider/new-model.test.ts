import { expect, it } from "vitest";

import { ApiFormat } from "@/gen/lemma/v1/provider_pb";

import { newModel } from "./new-model";

it.each([
    [ApiFormat.OPENAI, true, ["stream"]],
    [ApiFormat.UNSPECIFIED, true, ["stream"]],
    [ApiFormat.OPENAI_RESPONSES, false, ["stream", "store"]],
    [ApiFormat.ANTHROPIC, false, ["stream", "max_tokens"]],
    [ApiFormat.GEMINI, false, ["stream", "store"]],
] as const)(
    "creates an enabled streaming model for format %s with tool calling",
    (apiFormat, streamIncludeUsage, paramKeys) => {
        const created = newModel("m1", apiFormat);
        expect(created).toMatchObject({
            id: "m1",
            name: "m1",
            enabled: true,
            vendor: "",
            releaseDate: "",
            capabilities: { tools: true, streamIncludeUsage },
        });
        expect(created.contextWindow).toBeUndefined();
        expect(created.params.map((p) => p.key)).toEqual(paramKeys);
    },
);
