import { useId } from "react";

import { cn } from "@/ui/lib/cn";

type WordmarkSize = "default" | "lg" | "splash";

const SIZE_CLASSES: Record<WordmarkSize, string> = {
    default: "h-4.5",
    lg: "h-5.5",
    splash: "h-6",
};

const MARK_PATH =
    "M 42 28 H 88 L 150 152 H 120 L 87 86 L 62 136 H 32 L 72 56 H 42 Z";

const PATH_L = "M 0 16 H 13.5 V 76 H 44 V 88 H 0 Z";
const PATH_E =
    "M 50.8 65.5 H 13.4 C 14.2 74.2, 19.6 79.2, 27.4 79.2 C 33.4 79.2, 37.8 76.6, 40.5 72.2 L 49.8 77.4 C 45.2 85.0, 37.4 89.4, 27.0 89.4 C 11.4 89.4, 1.0 78.2, 1.0 62.0 C 1.0 45.8, 11.4 34.6, 26.4 34.6 C 41.6 34.6, 51.2 45.6, 51.2 61.2 C 51.2 62.8, 51.0 64.2, 50.8 65.5 Z M 13.6 56.2 H 38.8 C 38.0 48.6, 33.2 44.4, 26.4 44.4 C 19.6 44.4, 14.6 48.8, 13.6 56.2 Z";
const PATH_M =
    "M 0 36 H 12.2 V 43.2 C 15.6 37.6, 21.4 34.6, 28.4 34.6 C 35.8 34.6, 41.4 38.0, 44.2 44.2 C 48.0 38.0, 54.2 34.6, 61.8 34.6 C 72.2 34.6, 78.4 41.8, 78.4 54.4 V 88 H 65.6 V 56.2 C 65.6 48.6, 61.8 45.0, 56.2 45.0 C 50.2 45.0, 45.6 49.4, 45.6 56.8 V 88 H 32.8 V 56.2 C 32.8 48.6, 29.0 45.0, 23.4 45.0 C 17.4 45.0, 12.8 49.4, 12.8 56.8 V 88 H 0 Z";
const PATH_A =
    "M 41.2 36 H 53.8 V 88 H 41.2 V 80.6 C 37.4 86.2, 31.0 89.4, 23.4 89.4 C 10.2 89.4, 1.0 78.0, 1.0 62.0 C 1.0 46.0, 10.2 34.6, 23.4 34.6 C 31.0 34.6, 37.4 37.8, 41.2 43.4 Z M 27.4 45.4 C 19.4 45.4, 13.8 52.2, 13.8 62.0 C 13.8 71.8, 19.4 78.6, 27.4 78.6 C 35.4 78.6, 41.2 71.8, 41.2 62.0 C 41.2 52.2, 35.4 45.4, 27.4 45.4 Z";

interface WordmarkProps {
    label: string;
    size?: WordmarkSize | undefined;
}

/**
 * Horizontal brand lockup pairing the full-color lambda mark with geometric
 * sans vector outlines.
 */
export function Wordmark({ label, size = "default" }: WordmarkProps) {
    const uid = useId();
    const maskId = `${uid}-mask`;
    const blurLgId = `${uid}-lg`;
    const blurMdId = `${uid}-md`;

    return (
        <svg
            role="img"
            aria-label={label}
            data-slot="wordmark"
            data-size={size}
            viewBox="0 0 440 104"
            className={cn(
                "inline-block w-auto shrink-0 text-foreground select-none",
                SIZE_CLASSES[size],
            )}
        >
            <defs>
                <mask
                    id={maskId}
                    maskUnits="userSpaceOnUse"
                    x="0"
                    y="0"
                    width="180"
                    height="180"
                >
                    <path
                        d={MARK_PATH}
                        fill="#ffffff"
                    />
                </mask>
                <filter
                    id={blurLgId}
                    x="-50%"
                    y="-50%"
                    width="200%"
                    height="200%"
                    colorInterpolationFilters="sRGB"
                >
                    <feGaussianBlur stdDeviation="20" />
                </filter>
                <filter
                    id={blurMdId}
                    x="-50%"
                    y="-50%"
                    width="200%"
                    height="200%"
                    colorInterpolationFilters="sRGB"
                >
                    <feGaussianBlur stdDeviation="14" />
                </filter>
            </defs>
            <g transform="translate(-8 1.5) scale(0.57)">
                <g mask={`url(#${maskId})`}>
                    <rect
                        width="180"
                        height="180"
                        fill="#2164c2"
                    />
                    <circle
                        cx="52"
                        cy="42"
                        r="58"
                        fill="#8bbcfb"
                        filter={`url(#${blurLgId})`}
                    />
                    <circle
                        cx="138"
                        cy="144"
                        r="62"
                        fill="#16509f"
                        filter={`url(#${blurLgId})`}
                    />
                    <circle
                        cx="48"
                        cy="136"
                        r="46"
                        fill="#e385a9"
                        filter={`url(#${blurMdId})`}
                    />
                    <circle
                        cx="128"
                        cy="56"
                        r="38"
                        fill="#96ceb4"
                        opacity="0.55"
                        filter={`url(#${blurMdId})`}
                    />
                </g>
            </g>
            <g
                fill="currentColor"
                fillRule="evenodd"
                transform="translate(100 0)"
            >
                <path d={PATH_L} />
                <path
                    transform="translate(48 0)"
                    d={PATH_E}
                />
                <path
                    transform="translate(107 0)"
                    d={PATH_M}
                />
                <path
                    transform="translate(194 0)"
                    d={PATH_M}
                />
                <path
                    transform="translate(280 0)"
                    d={PATH_A}
                />
            </g>
        </svg>
    );
}
