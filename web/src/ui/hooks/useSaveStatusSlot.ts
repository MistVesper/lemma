import { createContext, useContext } from "react";

export const SaveStatusSlotContext = createContext<HTMLElement | null>(null);

/**
 * The element of the enclosing `SaveStatusHost` that holds the save status, or
 * null outside one.
 */
export function useSaveStatusSlot(): HTMLElement | null {
    return useContext(SaveStatusSlotContext);
}
