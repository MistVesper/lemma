import { clone, create } from "@bufbuild/protobuf";

import {
    ModelCapabilitiesSchema,
    ModelSchema,
    ParamSpecSchema,
} from "@/gen/lemma/v1/provider_pb";
import type { Model, ModelTemplate } from "@/gen/lemma/v1/provider_pb";

/**
 * An enabled model with the capabilities and parameters of `template`, the
 * defaults the engine gives a model missing from a provider list of the
 * template's format; a model without either when `template` is `undefined`.
 */
export function newModel(
    id: string,
    template: ModelTemplate | undefined,
): Model {
    return create(ModelSchema, {
        id,
        name: id,
        enabled: true,
        capabilities:
            template?.capabilities === undefined
                ? undefined
                : clone(ModelCapabilitiesSchema, template.capabilities),
        params:
            template?.params.map((param) => clone(ParamSpecSchema, param)) ??
            [],
    });
}
