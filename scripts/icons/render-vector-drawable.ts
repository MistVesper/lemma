/** One SVG child shape: its tag name and its attributes. */
export type IconShape = readonly [string, Readonly<Record<string, string>>];

const STROKE_WIDTH = 1.75;
/** Limit of the Android Lint `VectorPath` check. */
const MAX_PATH_DATA_LENGTH = 800;
const ANDROID_NAMESPACE =
    'xmlns:android="http://schemas.android.com/apk/res/android"';
const TOOLS_NAMESPACE = 'xmlns:tools="http://schemas.android.com/tools"';
const VECTOR_SIZE = `    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24"`;
const SHAPE_ATTRIBUTES: Readonly<Record<string, readonly string[]>> = {
    path: ["d"],
    circle: ["cx", "cy", "r"],
    ellipse: ["cx", "cy", "rx", "ry"],
    rect: ["x", "y", "width", "height", "rx", "ry"],
    line: ["x1", "y1", "x2", "y2"],
    polyline: ["points"],
    polygon: ["points"],
};

/**
 * Renders the shapes of a 24-unit icon as an Android vector drawable with a
 * 1.75 stroke. Throws on a tag or attribute it cannot represent, on a filled
 * shape its stroke does not cover, and on path data over 800 characters, the
 * limit of the Android Lint `VectorPath` check.
 */
export function renderVectorDrawable(
    name: string,
    shapes: readonly IconShape[],
): string {
    const paths = shapes.map((shape) => {
        checkAttributes(name, shape);
        return renderPath(checkedPathData(name, shape));
    });
    return `<vector ${ANDROID_NAMESPACE}
${VECTOR_SIZE}>
${paths.join("\n")}
</vector>
`;
}

/**
 * Renders the filled paths of a 24-unit single-color mark as an Android vector
 * drawable in black, which clients tint. Long path data suppresses the Android
 * Lint `VectorPath` check.
 */
export function renderBrandDrawable(pathData: readonly string[]): string {
    const isLong = pathData.some((data) => data.length > MAX_PATH_DATA_LENGTH);
    const paths = pathData.map(
        (data) => `    <path
        android:fillColor="#FF000000"
        android:fillType="evenOdd"
        android:pathData="${data}" />`,
    );
    return `<vector ${ANDROID_NAMESPACE}
${isLong ? `    ${TOOLS_NAMESPACE}\n` : ""}${VECTOR_SIZE}${isLong ? '\n    tools:ignore="VectorPath"' : ""}>
${paths.join("\n")}
</vector>
`;
}

function renderPath(pathData: string): string {
    return `    <path
        android:fillColor="#00000000"
        android:pathData="${pathData}"
        android:strokeColor="#FF000000"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:strokeWidth="${STROKE_WIDTH}" />`;
}

function checkAttributes(name: string, [tag, attributes]: IconShape): void {
    const geometry = SHAPE_ATTRIBUTES[tag];
    if (geometry === undefined) {
        throw new Error(`${name}: unsupported SVG tag <${tag}>`);
    }
    for (const attribute of Object.keys(attributes)) {
        if (
            attribute !== "key" &&
            attribute !== "fill" &&
            !geometry.includes(attribute)
        ) {
            throw new Error(
                `${name}: unsupported attribute ${attribute} on <${tag}>`,
            );
        }
    }
    const { fill = "none", r } = attributes;
    const strokeCoversFill = tag === "circle" && Number(r) <= STROKE_WIDTH / 2;
    if (fill !== "none" && !strokeCoversFill) {
        throw new Error(`${name}: unsupported filled <${tag}>`);
    }
}

function checkedPathData(name: string, shape: IconShape): string {
    const pathData = toPathData(name, shape);
    if (pathData.length > MAX_PATH_DATA_LENGTH) {
        throw new Error(
            `${name}: pathData has ${pathData.length} characters, over the ${MAX_PATH_DATA_LENGTH}-character limit`,
        );
    }
    return pathData;
}

function toPathData(name: string, [tag, attributes]: IconShape): string {
    const text = (attribute: string): string => {
        const value = attributes[attribute];
        if (value === undefined) {
            throw new Error(`${name}: <${tag}> has no ${attribute}`);
        }
        return value;
    };
    const number = (attribute: string): number =>
        parseNumber(name, text(attribute));

    switch (tag) {
        case "path":
            return text("d");
        case "circle":
            return ellipsePath(
                number("cx"),
                number("cy"),
                number("r"),
                number("r"),
            );
        case "ellipse":
            return ellipsePath(
                number("cx"),
                number("cy"),
                number("rx"),
                number("ry"),
            );
        case "rect": {
            const { x = "0", y = "0", rx, ry } = attributes;
            return rectPath(
                parseNumber(name, x),
                parseNumber(name, y),
                number("width"),
                number("height"),
                parseNumber(name, rx ?? ry ?? "0"),
                parseNumber(name, ry ?? rx ?? "0"),
            );
        }
        case "line":
            return `M${format(number("x1"))} ${format(number("y1"))}L${format(number("x2"))} ${format(number("y2"))}`;
        case "polyline":
            return pointsPath(name, text("points"));
        case "polygon":
            return `${pointsPath(name, text("points"))}z`;
        default:
            throw new Error(`${name}: unsupported SVG tag <${tag}>`);
    }
}

function ellipsePath(cx: number, cy: number, rx: number, ry: number): string {
    const radii = `${format(rx)} ${format(ry)}`;
    const width = format(2 * rx);
    return `M${format(cx - rx)} ${format(cy)}a${radii} 0 1 0 ${width} 0a${radii} 0 1 0 -${width} 0z`;
}

function rectPath(
    x: number,
    y: number,
    width: number,
    height: number,
    cornerX: number,
    cornerY: number,
): string {
    const rx = Math.min(cornerX, width / 2);
    const ry = Math.min(cornerY, height / 2);
    if (rx === 0 || ry === 0) {
        return `M${format(x)} ${format(y)}h${format(width)}v${format(height)}h${format(-width)}z`;
    }
    const across = format(width - 2 * rx);
    const down = format(height - 2 * ry);
    const corner = (dx: number, dy: number): string =>
        `a${format(rx)} ${format(ry)} 0 0 1 ${format(dx)} ${format(dy)}`;
    return [
        `M${format(x + rx)} ${format(y)}`,
        `h${across}${corner(rx, ry)}`,
        `v${down}${corner(-rx, ry)}`,
        `h${format(2 * rx - width)}${corner(-rx, -ry)}`,
        `v${format(2 * ry - height)}${corner(rx, -ry)}z`,
    ].join("");
}

function pointsPath(name: string, points: string): string {
    const values = points
        .trim()
        .split(/[\s,]+/u)
        .map((value) => parseNumber(name, value));
    if (values.length < 4 || values.length % 2 !== 0) {
        throw new Error(`${name}: malformed points "${points}"`);
    }
    const pairs: string[] = [];
    for (let index = 0; index < values.length; index += 2) {
        pairs.push(
            values
                .slice(index, index + 2)
                .map((value) => format(value))
                .join(" "),
        );
    }
    return `M${pairs.join("L")}`;
}

function parseNumber(name: string, value: string): number {
    const parsed = Number(value);
    if (value.trim() === "" || !Number.isFinite(parsed)) {
        throw new Error(`${name}: "${value}" is not a number`);
    }
    return parsed;
}

function format(value: number): string {
    return String(Number(value.toFixed(3)));
}
