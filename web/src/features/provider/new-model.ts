import { create } from "@bufbuild/protobuf";

import {
    ApiFormat,
    BoolDomainSchema,
    IntRangeDomainSchema,
    ModelCapabilitiesSchema,
    ModelSchema,
    ParamSpecSchema,
} from "@/gen/lemma/v1/provider_pb";
import type { Model, ParamSpec } from "@/gen/lemma/v1/provider_pb";

import { knownApiFormat } from "./api-format";

/**
 * An enabled tool-calling model with the streaming defaults the engine gives
 * models missing from a provider list.
 */
export function newModel(id: string, apiFormat: ApiFormat): Model {
    const format = knownApiFormat(apiFormat);
    return create(ModelSchema, {
        id,
        name: id,
        enabled: true,
        vendor: "",
        releaseDate: "",
        capabilities: create(ModelCapabilitiesSchema, {
            tools: true,
            streamIncludeUsage: format === ApiFormat.OPENAI,
        }),
        params: defaultParams(format),
    });
}

function defaultParams(format: ApiFormat): ParamSpec[] {
    const streamOn = create(ParamSpecSchema, {
        key: "stream",
        domain: {
            case: "flag",
            value: create(BoolDomainSchema, { defaultValue: true }),
        },
    });
    const storeOff = create(ParamSpecSchema, {
        key: "store",
        domain: {
            case: "flag",
            value: create(BoolDomainSchema, { defaultValue: false }),
        },
    });
    switch (format) {
        case ApiFormat.OPENAI_RESPONSES:
        case ApiFormat.GEMINI:
            return [streamOn, storeOff];
        case ApiFormat.ANTHROPIC:
            return [
                streamOn,
                create(ParamSpecSchema, {
                    key: "max_tokens",
                    domain: {
                        case: "intRange",
                        value: create(IntRangeDomainSchema, {
                            min: 1n,
                            max: 32_768n,
                            defaultValue: 32_768n,
                        }),
                    },
                }),
            ];
        default:
            return [streamOn];
    }
}
