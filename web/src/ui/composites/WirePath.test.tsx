import { render } from "@testing-library/react";
import { expect, it } from "vitest";

import { WirePath } from "./WirePath";

it.each([
    ["store", ["store"]],
    ["thinking.type", ["thinking.", "type"]],
    [
        'include[]: "reasoning.encrypted_content"',
        ['include[]: "reasoning.encrypted_content"'],
    ],
    ['tools[].type: "web_search"', ["tools[].", 'type: "web_search"']],
])("separates the last segment of %s from its parents", (path, parts) => {
    const { container } = render(<WirePath path={path} />);

    expect(
        [...container.querySelectorAll("span")].map(
            ({ textContent }) => textContent,
        ),
    ).toEqual(parts);
});
