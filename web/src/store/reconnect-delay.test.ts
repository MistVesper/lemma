import { expect, it } from "vitest";

import { reconnectDelayMs } from "./reconnect-delay";

it("waits 500 ms for the first failure, doubles per failure, and caps at 10 s", () => {
    expect(
        [1, 2, 3, 4, 5, 6, 7, 8, 200].map((failures) =>
            reconnectDelayMs(failures),
        ),
    ).toEqual([500, 1000, 2000, 4000, 8000, 10_000, 10_000, 10_000, 10_000]);
});
