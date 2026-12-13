import {
    getVariants,
    IconWrapper,
    useAnimateIconContext,
} from "@animate-ui/react/icons";
import type { IconProps } from "@animate-ui/react/icons";
import { motion } from "motion/react";
import type { Variants } from "motion/react";

type SlidersHorizontalProps = IconProps<keyof typeof animations>;

const transition = { ease: "easeInOut", duration: 0.4 } as const;

const animations = {
    default: {
        line1: { initial: { x2: 10 }, animate: { x2: 4, transition } },
        line2: {
            initial: { x1: 14, x2: 14 },
            animate: { x1: 8, x2: 8, transition },
        },
        line3: { initial: { x1: 14 }, animate: { x1: 8, transition } },
        line4: { initial: { x2: 8 }, animate: { x2: 16, transition } },
        line5: {
            initial: { x1: 8, x2: 8 },
            animate: { x1: 16, x2: 16, transition },
        },
        line6: { initial: { x1: 12 }, animate: { x1: 20, transition } },
        line7: { initial: { x2: 12 }, animate: { x2: 7, transition } },
        line8: {
            initial: { x1: 16, x2: 16 },
            animate: { x1: 11, x2: 11, transition },
        },
        line9: { initial: { x1: 16 }, animate: { x1: 11, transition } },
    } satisfies Record<string, Variants>,
} as const;

const LINES = [
    ["line1", 3, 5, 10, 5],
    ["line2", 14, 3, 14, 7],
    ["line3", 14, 5, 21, 5],
    ["line4", 3, 12, 8, 12],
    ["line5", 8, 10, 8, 14],
    ["line6", 12, 12, 21, 12],
    ["line7", 3, 19, 12, 19],
    ["line8", 16, 17, 16, 21],
    ["line9", 16, 19, 21, 19],
] as const;

function IconComponent({ size, ...props }: SlidersHorizontalProps) {
    const { controls } = useAnimateIconContext();
    const variants: Record<keyof (typeof animations)["default"], Variants> =
        getVariants(animations);
    const animate = controls === undefined ? {} : { animate: controls };

    return (
        <motion.svg
            xmlns="http://www.w3.org/2000/svg"
            width={size}
            height={size}
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth={2}
            strokeLinecap="round"
            strokeLinejoin="round"
            {...props}
        >
            {LINES.map(([key, x1, y1, x2, y2]) => (
                <motion.line
                    key={key}
                    x1={x1}
                    y1={y1}
                    x2={x2}
                    y2={y2}
                    variants={variants[key]}
                    initial="initial"
                    {...animate}
                />
            ))}
        </motion.svg>
    );
}

function SlidersHorizontal(props: SlidersHorizontalProps) {
    return (
        <IconWrapper
            icon={IconComponent}
            {...props}
        />
    );
}

export { SlidersHorizontal as SlidersHorizontalIcon };
