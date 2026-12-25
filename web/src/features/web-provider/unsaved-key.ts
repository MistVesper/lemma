import type { WebProvider } from "./store";

/**
 * Whether `draft` holds an API key that is not stored; a blank one is not
 * saved.
 */
export function isUnsavedKey(draft: string, provider: WebProvider): boolean {
    const key = draft.trim();
    return key !== "" && key !== provider.apiKey;
}
