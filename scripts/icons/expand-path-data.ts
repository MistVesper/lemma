const COMMAND = /([A-Za-z])([^A-Za-z]*)/gu;
const NUMBER = /^[\s,]*([-+]?(?:\d+\.?\d*|\.\d+))/u;
const ARC_FLAG = /^[\s,]*([01])/u;
const ARGUMENT_COUNTS: Readonly<Record<string, number>> = {
    a: 7,
    c: 6,
    h: 1,
    l: 2,
    m: 2,
    q: 4,
    s: 4,
    t: 2,
    v: 1,
    z: 0,
};

/**
 * Rewrites minified SVG path data with a separator between all arguments, as
 * Android does not split arc flags from the number that follows them.
 */
export function expandPathData(name: string, pathData: string): string {
    return [...pathData.matchAll(COMMAND)]
        .map(([, command = "", text = ""]) => {
            const count = ARGUMENT_COUNTS[command.toLowerCase()];
            if (count === undefined) {
                throw new Error(`${name}: unsupported path command ${command}`);
            }
            const values = readArguments(name, command, text);
            if (count === 0 ? values.length > 0 : values.length % count !== 0) {
                throw new Error(`${name}: malformed path command ${command}`);
            }
            return `${command}${values.join(",")}`;
        })
        .join("");
}

function readArguments(name: string, command: string, text: string): number[] {
    const values: number[] = [];
    let rest = text.trimEnd();
    while (rest !== "") {
        const position = values.length % 7;
        const isFlag =
            command.toLowerCase() === "a" && (position === 3 || position === 4);
        const match = (isFlag ? ARC_FLAG : NUMBER).exec(rest);
        if (match === null) {
            throw new Error(`${name}: malformed path command ${command}`);
        }
        values.push(Number(match[1]));
        rest = rest.slice(match[0].length);
    }
    return values;
}
