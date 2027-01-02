import { render } from "@testing-library/react";
import { expect, it } from "vitest";

import { WireOptionLabel } from "./WireOptionLabel";

it.each([
    ["Medium", "medium", "medium"],
    ["Low", "LOW", "LOW"],
    ["Extra high", "xhigh", "Extra high xhigh"],
    ["中", "medium", "中 medium"],
])("shows %s with %s as %s", (label, wire, text) => {
    const { container } = render(
        <WireOptionLabel
            label={label}
            wire={wire}
        />,
    );

    expect(container.textContent).toBe(text);
});
