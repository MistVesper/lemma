import { useRef, useState } from "react";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { Model } from "@/gen/wire/Model";
import { toFailure } from "@/rpc/errors";

import { addModels } from "./models-change";
import type { ModelsChange } from "./models-change";

/**
 * Why picked models did not join the list; without a `failure` the save itself
 * was refused, or an edit it depends on.
 */
interface AddRefusal {
    failure: ClientFailure | undefined;
}

/**
 * The upstream list of the last fetch and the picks from it. A closed picker
 * keeps its content while the dialog fades out, and `version` tells one fetched
 * list from the next.
 */
export type FetchFlow =
    | { case: "idle"; failure?: ClientFailure | undefined }
    | { case: "fetching" }
    | {
          case: "picking";
          version: number;
          remote: string[];
          adding: boolean;
          refusal?: AddRefusal | undefined;
          open: boolean;
      };

/** The manual addition of one model by its ID. */
type AddFlow =
    | { case: "closed" }
    | { case: "editing"; draftId: string; failure?: ClientFailure | undefined }
    | { case: "adding"; draftId: string };

type AddOutcome =
    | { case: "added" }
    | { case: "canceled" }
    | { case: "refused"; refusal: AddRefusal };

export interface ModelSource {
    /**
     * Resolves the models of `ids`, or null when edits they depend on were
     * refused.
     */
    onNewModels: (ids: string[]) => Promise<Model[] | null>;
    /**
     * Saves the change named `key` to the stored models; resolves whether it
     * was stored.
     */
    onChange: (key: string, change: ModelsChange) => Promise<boolean>;
    /** Resolves the upstream models, or null like `onNewModels`. */
    onFetch: () => Promise<string[] | null>;
}

const CLOSED: AddFlow = { case: "closed" };

/**
 * The two ways to add models to `models`: picks from the fetched upstream list
 * and typed IDs. Each keeps its own progress and failure.
 */
export function useModelAdditions(
    models: Model[],
    { onNewModels, onChange, onFetch }: ModelSource,
) {
    const [fetchFlow, setFetchFlow] = useState<FetchFlow>({ case: "idle" });
    const [addFlow, setAddFlow] = useState<AddFlow>(CLOSED);
    const latestVersion = useRef(0);

    const add = async (key: string, ids: string[]): Promise<AddOutcome> => {
        let created: Model[] | null;
        try {
            created = await onNewModels(ids);
        } catch (cause) {
            const failure = toFailure(cause);
            return failure === undefined
                ? { case: "canceled" }
                : { case: "refused", refusal: { failure } };
        }
        const added =
            created !== null &&
            (addModels(created)(models) === models ||
                (await onChange(key, addModels(created))));
        return added
            ? { case: "added" }
            : { case: "refused", refusal: { failure: undefined } };
    };

    const fetchRemote = async () => {
        if (fetchFlow.case === "fetching") {
            return;
        }
        setFetchFlow({ case: "fetching" });
        try {
            const remote = await onFetch();
            if (remote === null) {
                setFetchFlow({ case: "idle" });
                return;
            }
            latestVersion.current += 1;
            setFetchFlow({
                case: "picking",
                version: latestVersion.current,
                remote,
                adding: false,
                open: true,
            });
        } catch (cause) {
            setFetchFlow({ case: "idle", failure: toFailure(cause) });
        }
    };

    /** Adds `picked`, keeping the picker open unless all of them are stored. */
    const addPicked = async (picked: string[]) => {
        if (
            fetchFlow.case !== "picking" ||
            !fetchFlow.open ||
            fetchFlow.adding
        ) {
            return;
        }
        const { version } = fetchFlow;
        setFetchFlow({ ...fetchFlow, adding: true, refusal: undefined });
        const outcome = await add(`add:picked:${version}`, picked);
        setFetchFlow((current) =>
            current.case === "picking" && current.version === version
                ? {
                      ...current,
                      adding: false,
                      refusal:
                          outcome.case === "refused"
                              ? outcome.refusal
                              : undefined,
                      open: current.open && outcome.case !== "added",
                  }
                : current,
        );
    };

    const closePicker = () =>
        setFetchFlow((current) =>
            current.case === "picking" ? { ...current, open: false } : current,
        );

    const toggleField = () =>
        setAddFlow((current) =>
            current.case === "closed"
                ? { case: "editing", draftId: "" }
                : CLOSED,
        );

    const typeId = (draftId: string) =>
        setAddFlow((current) =>
            current.case === "editing" ? { case: "editing", draftId } : current,
        );

    const confirmId = async () => {
        if (addFlow.case !== "editing") {
            return;
        }
        const draftId = addFlow.draftId.trim();
        if (draftId === "" || models.some(({ id }) => id === draftId)) {
            setAddFlow(CLOSED);
            return;
        }
        const adding: AddFlow = { case: "adding", draftId };
        setAddFlow(adding);
        const outcome = await add(`add:${draftId}`, [draftId]);
        const settled: AddFlow =
            outcome.case === "added"
                ? CLOSED
                : {
                      case: "editing",
                      draftId,
                      failure:
                          outcome.case === "refused"
                              ? outcome.refusal.failure
                              : undefined,
                  };
        setAddFlow((current) => (current === adding ? settled : current));
    };

    return {
        fetchFlow,
        fetchRemote,
        addPicked,
        closePicker,
        addFlow,
        toggleField,
        typeId,
        confirmId,
        closeField: () => setAddFlow(CLOSED),
    };
}
