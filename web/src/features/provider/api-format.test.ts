import { expect, it } from "vitest";

import { API_FORMATS, ApiFormat, knownApiFormat } from "./api-format";

it("keeps every supported format and reads any other wire value as OpenAI", () => {
    expect(API_FORMATS.map(knownApiFormat)).toEqual(API_FORMATS);
    expect(knownApiFormat(ApiFormat.UNSPECIFIED)).toBe(ApiFormat.OPENAI);
});
