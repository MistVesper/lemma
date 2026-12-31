import { i18n } from "@/i18n";
import { failureText } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { showFailureTextToast } from "@/store/failure-toast";

/** `drafts` with `text` under `key`, or without `key` when `text` is empty. */
export function withDraft(
    drafts: Record<string, string>,
    key: string,
    text: string,
): Record<string, string> {
    if (text !== "") {
        return { ...drafts, [key]: text };
    }
    const { [key]: _removed, ...rest } = drafts;
    return key in drafts ? rest : drafts;
}

/** The session a draft request names; none for the session not created yet. */
export function draftSession(sessionKey: string): { sessionId?: string } {
    return sessionKey === "" ? {} : { sessionId: sessionKey };
}

/**
 * Runs a session-controlled save, returning `"refused"` when another client
 * controls it.
 */
export async function runControlledSave(
    write: () => Promise<unknown>,
): Promise<"saved" | "refused"> {
    try {
        await write();
        return "saved";
    } catch (error) {
        if (isControlledElsewhere(error)) {
            return "refused";
        }
        throw error;
    }
}

/** Whether the engine refused a change because another client has control. */
function isControlledElsewhere(error: unknown): boolean {
    const failure = toFailure(error);
    return (
        failure?.case === "answered" &&
        failure.value.reason === "session_controlled_elsewhere"
    );
}

/** Says why a draft was not saved; a canceled save shows nothing. */
export function showDraftSaveFailure(error: unknown): void {
    const failure = toFailure(error);
    if (failure !== undefined) {
        showFailureTextToast(
            failure,
            i18n.t("session.draftSaveFailed", {
                reason: failureText(failure, i18n.t),
            }),
            i18n.t,
        );
    }
}
