import { expect, it } from "vitest";

import { i18n } from "@/i18n";

import { directoriesLabel } from "./directories-label";

it.each([
    [[], "Default workspace"],
    [["C:\\work\\project\\"], "project"],
    [["/work/alpha", "/work/beta"], "alpha +1"],
    [["/work/alpha", "/work/beta", "/srv/data"], "alpha +2"],
])("names the directories %j as %s", (directories, label) => {
    expect(directoriesLabel(directories, i18n.t)).toBe(label);
});
