export type Point2D = readonly [number, number];

export type Contour = readonly Point2D[];

export interface GlyphShape {
    contours: readonly Contour[];
    minX: number;
    maxX: number;
    minY: number;
    maxY: number;
}

/** Parses absolute M/L/H/V/C/Z SVG paths into flattened polygon contours. */
export function parseSvgPathToContours(
    d: string,
    tx: number,
    ty: number,
    curveSteps: number,
): GlyphShape {
    const tokens = d.match(/[A-Za-z]|-?\d*\.?\d+/gu) ?? [];
    const contours: Point2D[][] = [];
    let current: Point2D[] = [];
    let cx = 0;
    let cy = 0;
    let index = 0;
    let cmd = "";

    const nextNum = (): number => {
        const raw = tokens[index];
        index += 1;
        if (raw === undefined) {
            throw new Error(`Unexpected end of SVG path after command ${cmd}`);
        }
        return Number(raw);
    };

    const pushPt = (x: number, y: number): void => {
        const px = x + tx;
        const py = y + ty;
        const prev = current.at(-1);
        if (
            prev !== undefined &&
            Math.hypot(prev[0] - px, prev[1] - py) < 1e-4
        ) {
            return;
        }
        current.push([px, py]);
    };

    const closeCurrent = (): void => {
        if (current.length >= 3) {
            const first = current[0];
            const last = current.at(-1);
            if (
                first !== undefined &&
                last !== undefined &&
                Math.hypot(first[0] - last[0], first[1] - last[1]) < 1e-4
            ) {
                current.pop();
            }
            contours.push(current);
        }
        current = [];
    };

    while (index < tokens.length) {
        const token = tokens[index];
        if (token === undefined) {
            break;
        }
        if (/^[A-Za-z]$/u.test(token)) {
            cmd = token;
            index += 1;
            if (cmd === "Z" || cmd === "z") {
                closeCurrent();
            }
            continue;
        }
        if (cmd === "M") {
            closeCurrent();
            cx = nextNum();
            cy = nextNum();
            pushPt(cx, cy);
            cmd = "L";
        } else if (cmd === "L") {
            cx = nextNum();
            cy = nextNum();
            pushPt(cx, cy);
        } else if (cmd === "H") {
            cx = nextNum();
            pushPt(cx, cy);
        } else if (cmd === "V") {
            cy = nextNum();
            pushPt(cx, cy);
        } else if (cmd === "C") {
            const x1 = nextNum();
            const y1 = nextNum();
            const x2 = nextNum();
            const y2 = nextNum();
            const x3 = nextNum();
            const y3 = nextNum();
            sampleCubic(cx, cy, x1, y1, x2, y2, x3, y3, curveSteps, pushPt);
            cx = x3;
            cy = y3;
        } else {
            throw new Error(`Unsupported SVG path command: ${cmd}`);
        }
    }
    closeCurrent();
    return { contours, ...contourBounds(contours) };
}

function sampleCubic(
    x0: number,
    y0: number,
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    x3: number,
    y3: number,
    steps: number,
    push: (x: number, y: number) => void,
): void {
    for (let step = 1; step <= steps; step++) {
        const t = step / steps;
        const mt = 1 - t;
        const bx =
            mt * mt * mt * x0 +
            3 * mt * mt * t * x1 +
            3 * mt * t * t * x2 +
            t * t * t * x3;
        const by =
            mt * mt * mt * y0 +
            3 * mt * mt * t * y1 +
            3 * mt * t * t * y2 +
            t * t * t * y3;
        push(bx, by);
    }
}

function contourBounds(contours: readonly Contour[]): {
    minX: number;
    maxX: number;
    minY: number;
    maxY: number;
} {
    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    for (const contour of contours) {
        for (const [x, y] of contour) {
            if (x < minX) {
                minX = x;
            }
            if (x > maxX) {
                maxX = x;
            }
            if (y < minY) {
                minY = y;
            }
            if (y > maxY) {
                maxY = y;
            }
        }
    }
    return { minX, maxX, minY, maxY };
}
