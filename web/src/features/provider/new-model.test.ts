import { create } from "@bufbuild/protobuf";
import { expect, it } from "vitest";

import {
    ApiFormat,
    BoolDomainSchema,
    ModelCapabilitiesSchema,
    ModelTemplateSchema,
    ParamSpecSchema,
} from "@/gen/lemma/v1/provider_pb";

import { newModel } from "./new-model";

it("copies the template's capabilities and parameters into an enabled model", () => {
    const template = create(ModelTemplateSchema, {
        apiFormat: ApiFormat.OPENAI,
        capabilities: create(ModelCapabilitiesSchema, {
            tools: true,
            streamIncludeUsage: true,
        }),
        params: [
            create(ParamSpecSchema, {
                key: "stream",
                domain: {
                    case: "flag",
                    value: create(BoolDomainSchema, { defaultValue: true }),
                },
            }),
        ],
    });

    const created = newModel("m1", template);

    expect(created).toMatchObject({
        id: "m1",
        name: "m1",
        enabled: true,
        vendor: "",
        releaseDate: "",
        capabilities: { tools: true, streamIncludeUsage: true },
    });
    expect(created.contextWindow).toBeUndefined();
    expect(created.params.map((param) => param.key)).toEqual(["stream"]);
    expect(created.capabilities).not.toBe(template.capabilities);
    expect(created.params[0]).not.toBe(template.params[0]);
});

it("creates a bare enabled model without a template", () => {
    const created = newModel("m1", undefined);

    expect(created.enabled).toBe(true);
    expect(created.capabilities).toBeUndefined();
    expect(created.params).toEqual([]);
});
