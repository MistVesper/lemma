import type { Model } from "@/gen/wire/Model";

/** Changes a model list; returns the same array to leave it as it is. */
export type ModelsChange = (models: Model[]) => Model[];

/** Appends those of `created` that the list lacks. */
export const addModels =
    (created: readonly Model[]): ModelsChange =>
    (models) => {
        const ids = new Set(models.map((model) => model.id));
        const fresh = created.filter((model) => !ids.has(model.id));
        return fresh.length === 0 ? models : [...models, ...fresh];
    };

export const removeModel =
    (id: string): ModelsChange =>
    (models) =>
        models.filter((model) => model.id !== id);

export const setModelEnabled =
    (id: string, enabled: boolean): ModelsChange =>
    (models) =>
        models.map((model) =>
            model.id === id ? { ...model, enabled } : model,
        );

/** Replaces a model by its edited copy, which leaves its enabled flag alone. */
export const editModel =
    (edited: Model): ModelsChange =>
    (models) =>
        models.map((model) =>
            model.id === edited.id
                ? { ...edited, enabled: model.enabled }
                : model,
        );
