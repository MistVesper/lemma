import { LucideProvider } from "lucide-react";
import type { ReactNode } from "react";

/** Applies the shared 1.75 stroke width to every interface icon in the tree. */
export function IconProvider({ children }: { children: ReactNode }) {
    return <LucideProvider strokeWidth={1.75}>{children}</LucideProvider>;
}
