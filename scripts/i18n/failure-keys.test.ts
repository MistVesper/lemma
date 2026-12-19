import assert from "node:assert/strict";
import test from "node:test";

import { checkFailureKeys } from "./failure-keys.ts";
import type { MessageEntry } from "./message-entry.ts";
import { readI18nSource } from "./read-i18n.ts";

const PROTO = `syntax = "proto3";

package lemma.v1;

// A user-facing failure.
message Failure {
  oneof kind {
    InvalidArgument invalid_argument = 1;
    NotFound not_found = 2;
  }
  string detail = 10;
}

message InvalidArgument {
  enum Reason {
    REASON_UNSPECIFIED = 0;
    // One or more request fields broke a rule.
    REASON_FIELD = 1;
  }
  Reason reason = 1;
  repeated FieldViolation fields = 2;
}

message FieldViolation {
  enum Field {
    FIELD_UNSPECIFIED = 0;
    FIELD_PROVIDER_BASE_URL = 1;
  }
  enum Rule {
    RULE_UNSPECIFIED = 0;
    RULE_OUT_OF_RANGE = 1;
  }
  Field field = 1;
  Rule rule = 2;
}

message NotFound {
  enum Resource {
    RESOURCE_UNSPECIFIED = 0;
    RESOURCE_SESSION = 1;
  }
  Resource resource = 1;
}
`;

const MESSAGES = {
    failure: {
        notFound: {
            session: { en: "This session no longer exists", zh: "会话不存在" },
        },
        field: { providerBaseUrl: { en: "Base URL", zh: "接口地址" } },
        rule: {
            outOfRange: {
                params: { field: "string" },
                en: "{field} is out of range",
                zh: "{field}超出允许范围",
            },
        },
    },
};

function entries(source: unknown): MessageEntry[] {
    return readI18nSource(source, "fixture.yaml");
}

void test("accepts failure keys that match the proto", () => {
    assert.doesNotThrow(() =>
        checkFailureKeys(PROTO, entries(MESSAGES), "fixture.yaml"),
    );
});

void test("reports a failure key the proto declares and messages omit", () => {
    const source = {
        failure: { field: MESSAGES.failure.field, rule: MESSAGES.failure.rule },
    };
    assert.throws(
        () => checkFailureKeys(PROTO, entries(source), "fixture.yaml"),
        {
            message:
                "fixture.yaml: failure keys differ from proto/lemma/v1/errors.proto: missing failure.notFound.session",
        },
    );
});

void test("reports a failure key the proto does not declare", () => {
    const source = {
        failure: {
            ...MESSAGES.failure,
            notFound: {
                ...MESSAGES.failure.notFound,
                provider: {
                    en: "This provider no longer exists",
                    zh: "服务商不存在",
                },
            },
        },
    };
    assert.throws(
        () => checkFailureKeys(PROTO, entries(source), "fixture.yaml"),
        {
            message:
                "fixture.yaml: failure keys differ from proto/lemma/v1/errors.proto: extra failure.notFound.provider",
        },
    );
});

void test("reports a rule entry without the field parameter", () => {
    const source = {
        failure: {
            ...MESSAGES.failure,
            rule: { outOfRange: { en: "Out of range", zh: "超出允许范围" } },
        },
    };
    assert.throws(
        () => checkFailureKeys(PROTO, entries(source), "fixture.yaml"),
        {
            message:
                "fixture.yaml: failure.rule.outOfRange: must declare only the field string parameter",
        },
    );
});

void test("reports a failure entry that leaves out a platform", () => {
    const source = {
        failure: {
            ...MESSAGES.failure,
            field: {
                providerBaseUrl: {
                    platforms: ["web"],
                    en: "Base URL",
                    zh: "接口地址",
                },
            },
        },
    };
    assert.throws(
        () => checkFailureKeys(PROTO, entries(source), "fixture.yaml"),
        {
            message:
                "fixture.yaml: failure.field.providerBaseUrl: must target web and android",
        },
    );
});
