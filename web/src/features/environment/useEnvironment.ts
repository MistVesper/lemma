import { createLoadedHook } from "@/store/loaded-hook";

import { useEnvironmentStore } from "./store";

export const useEnvironment = createLoadedHook(useEnvironmentStore);
