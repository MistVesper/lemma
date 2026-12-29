import { fail } from "./message-entry.ts";
import type { Language, MessageEntry } from "./message-entry.ts";

interface StyledText {
    /** Dotted key path of the entry. */
    key: string;
    /** Last segment of the key path, whose suffix names the role of the text. */
    name: string;
    language: Language;
    /** The text with its literal braces unescaped. */
    text: string;
}

const DESCRIPTION_NAME = /(?:desc|description|warning)$/iu;
const COMPOSER_PLACEHOLDER = "session.inputPlaceholder";
const TECHNICAL_EXAMPLE = /^[a-z]+-\S+$/u;

const PERIOD: Record<Language, string> = { en: ".", zh: "。" };
const SENTENCE_BREAK: Record<Language, RegExp> = {
    en: /(?<=[.!?])\s+/u,
    zh: /(?<=[。！？])/u,
};
const PLACEHOLDER_COMMAND: Record<Language, RegExp> = {
    en: /^(?:Enter|Type|Input|Please)\s/iu,
    zh: /^(?:请|输入)/u,
};

const FAILURE_SENTENCE = /^failure\.(?:reason|client)\./u;
const COMMA_SPLICE =
    /, (?:add|change|check|choose|close|contact|delete|enable|enter|open|pick|reduce|remove|restart|retry|save|see|select|set|sign|start|switch|take|top|try|turn|update|use|wait)\b/iu;

const ENGLISH_APOLOGY = /\b(?:please|sorry|oops)\b/iu;
const CHINESE_FILLER = /您|进行/u;
const REQUEST_ALLOWED = /^(?:failure\..+|common\.engineFailureHint)$/u;

const PARAMETER = /\{[A-Za-z_][A-Za-z0-9_]*\}/gu;
const WORD = /[A-Za-z][A-Za-z'-]*/gu;
const PROPER_NOUNS: ReadonlySet<string> = new Set([
    "AI",
    "API",
    "Anthropic",
    "DeepSeek",
    "Enter",
    "GLM",
    "Gemini",
    "Google",
    "HTTP",
    "I",
    "ID",
    "JSON",
    "K",
    "Kimi",
    "Lemma",
    "OpenAI",
    "P",
    "PATH",
    "Qwen",
    "SDK",
    "URL",
    "URLs",
]);
/** Names whose common words are capitalized only as part of the name. */
const PRODUCT_NAMES =
    /\b(?:Anthropic Messages|Chat Completions|Google Generative AI|Google Search|OpenAI Chat Completions|OpenAI Responses|Server-Sent Events)\b/gu;

const HALF_WIDTH_PUNCTUATION = /\p{Script=Han}[,;:!?]|[,;:!?]\p{Script=Han}/u;
const MISSPACED_LATIN =
    /\p{Script=Han}(?:| {2,})[A-Za-z0-9{]|[A-Za-z0-9}](?:| {2,})\p{Script=Han}/u;
const FIELD_RULE_START = /^\{field\}(?=\p{Script=Han})/u;

const CHECKS: readonly ((styled: StyledText) => string | undefined)[] = [
    checkEllipsis,
    checkPeriod,
    checkPlaceholder,
    checkFailureSentence,
    checkTone,
    checkSentenceCase,
    checkChinesePunctuation,
    checkLatinSpacing,
];

/**
 * Fails when a text of `entry` breaks the rules of
 * i18n/README.md#writing-ui-text.
 */
export function checkStyle(entry: MessageEntry, file: string): void {
    const key = entry.keyPath.join(".");
    const name = entry.keyPath.at(-1) ?? "";
    for (const language of ["en", "zh"] as const) {
        const message = entry[language];
        const forms: [string[], string][] =
            typeof message === "string"
                ? [[[], message]]
                : Object.entries(message).map(([form, text]) => [[form], text]);
        for (const [form, raw] of forms) {
            const text = raw.replaceAll(/\\([{}])/gu, "$1");
            for (const check of CHECKS) {
                const problem = check({ key, name, language, text });
                if (problem !== undefined) {
                    fail(file, [...entry.keyPath, language, ...form], problem);
                }
            }
        }
    }
}

function checkPeriod({ name, language, text }: StyledText): string | undefined {
    const period = PERIOD[language];
    const sentences = text
        .split(SENTENCE_BREAK[language])
        .filter((sentence) => sentence !== "");
    const required = DESCRIPTION_NAME.test(name) || sentences.length > 1;
    if (required === text.endsWith(period)) {
        return undefined;
    }
    return required
        ? `must end with "${period}"`
        : `must not end with "${period}"`;
}

function checkPlaceholder({
    key,
    name,
    language,
    text,
}: StyledText): string | undefined {
    return name.endsWith("Placeholder") &&
        key !== COMPOSER_PLACEHOLDER &&
        PLACEHOLDER_COMMAND[language].test(text)
        ? "must show an example or a noun instead of a command"
        : undefined;
}

function checkFailureSentence({
    key,
    language,
    text,
}: StyledText): string | undefined {
    return language === "en" &&
        FAILURE_SENTENCE.test(key) &&
        COMMA_SPLICE.test(text)
        ? "must start the next step as a new sentence"
        : undefined;
}

function checkEllipsis({ text }: StyledText): string | undefined {
    return text.includes("...") ? 'must use "…" for an ellipsis' : undefined;
}

function checkTone({ key, language, text }: StyledText): string | undefined {
    const banned = (language === "en" ? ENGLISH_APOLOGY : CHINESE_FILLER).exec(
        text,
    );
    if (banned !== null) {
        return `must not contain "${banned[0]}"`;
    }
    const requests = text.replaceAll("请求", "").split("请").length - 1;
    if (requests > 1) {
        return 'must contain "请" at most once';
    }
    return requests === 1 && !REQUEST_ALLOWED.test(key)
        ? 'must not contain "请" outside failure and recovery texts'
        : undefined;
}

function checkSentenceCase({
    name,
    language,
    text,
}: StyledText): string | undefined {
    if (
        language === "zh" ||
        (name.endsWith("Placeholder") && TECHNICAL_EXAMPLE.test(text))
    ) {
        return undefined;
    }
    for (const sentence of text
        .replaceAll(PRODUCT_NAMES, "Lemma")
        .split(SENTENCE_BREAK.en)) {
        for (const item of sentence.split(" · ")) {
            if (/^[a-z]/u.test(item)) {
                return `must capitalize the first word of "${item}"`;
            }
            const words = item.replaceAll(PARAMETER, "0").matchAll(WORD);
            for (const { 0: word, index } of words) {
                const noun = word.replace(/'s$/u, "");
                if (
                    index > 0 &&
                    /[A-Z]/u.test(noun) &&
                    !PROPER_NOUNS.has(noun)
                ) {
                    return `must use sentence case; "${word}" is not a listed proper noun`;
                }
            }
        }
    }
    return undefined;
}

function checkChinesePunctuation({
    language,
    text,
}: StyledText): string | undefined {
    return language === "zh" && HALF_WIDTH_PUNCTUATION.test(text)
        ? "must use full-width punctuation beside Chinese characters"
        : undefined;
}

function checkLatinSpacing({
    key,
    language,
    text,
}: StyledText): string | undefined {
    if (language === "en") {
        return undefined;
    }
    const fieldRule = key.startsWith("failure.rule.");
    if (fieldRule && !FIELD_RULE_START.test(text)) {
        return "must start with {field} directly followed by a Chinese character";
    }
    return MISSPACED_LATIN.test(
        fieldRule ? text.replace(FIELD_RULE_START, "") : text,
    )
        ? "must put one space between Chinese characters and Latin letters, digits, or parameters"
        : undefined;
}
