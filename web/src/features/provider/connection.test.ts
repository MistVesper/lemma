import { expect, it } from "vitest";

import { connectionPatch } from "./connection";

it("patches only trimmed fields that differ from saved", () => {
    const saved = {
        apiKey: "sk-1",
        baseUrl: "https://a.example.com",
        apiPath: "",
        modelsPath: "",
    };

    expect(connectionPatch(saved, saved)).toEqual({});
    expect(connectionPatch({ ...saved, apiKey: " sk-1 " }, saved)).toEqual({});
    expect(
        connectionPatch(
            {
                apiKey: "   ",
                baseUrl: "https://b.example.com ",
                apiPath: " /v2/chat ",
                modelsPath: " /v2/models ",
            },
            saved,
        ),
    ).toEqual({
        apiKey: "",
        baseUrl: "https://b.example.com",
        apiPath: "/v2/chat",
        modelsPath: "/v2/models",
    });
    expect(connectionPatch({ ...saved, apiKey: " sk-2 " }, saved)).toEqual({
        apiKey: "sk-2",
    });
    expect(
        connectionPatch({ ...saved, apiKey: "   " }, { ...saved, apiKey: "" }),
    ).toEqual({});
});
