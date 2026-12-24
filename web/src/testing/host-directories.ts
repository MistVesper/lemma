import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import type { ListDirectoriesRequest } from "@/gen/wire/ListDirectoriesRequest";

import { rpcFailure } from "./engine";

const START = "";

/** The directories of a Windows host by path, with its drives at `START`. */
const LISTINGS: Record<string, ListDirectoriesReply> = {
    [START]: {
        entries: [
            { name: "C:\\Users\\me", path: "C:\\Users\\me" },
            { name: "C:\\", path: "C:\\" },
        ],
    },
    "C:\\": {
        current: "C:\\",
        entries: [
            { name: "lemma-data", path: "C:\\lemma-data" },
            { name: "work", path: "C:\\work" },
        ],
    },
    "C:\\work": {
        current: "C:\\work",
        parent: "C:\\",
        entries: [
            { name: "alpha", path: "C:\\work\\alpha" },
            { name: "beta", path: "C:\\work\\beta" },
        ],
    },
    "C:\\work\\alpha": {
        current: "C:\\work\\alpha",
        parent: "C:\\work",
        entries: [],
    },
    "C:\\work\\beta": {
        current: "C:\\work\\beta",
        parent: "C:\\work",
        entries: [],
    },
};

/**
 * A `listDirectories` of a Windows host with `C:\\work\\alpha` and
 * `C:\\work\\beta`, which refuses the data directory `C:\\lemma-data`.
 */
export const listHostDirectories = ({
    path = START,
}: ListDirectoriesRequest): Promise<ListDirectoriesReply> => {
    const listing = LISTINGS[path];
    return listing === undefined
        ? Promise.reject(rpcFailure("data_dir_forbidden", path))
        : Promise.resolve(listing);
};
