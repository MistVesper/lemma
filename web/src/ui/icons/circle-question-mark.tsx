import {
    getVariants,
    IconWrapper,
    useAnimateIconContext,
} from "@animate-ui/react/icons";
import type { IconProps } from "@animate-ui/react/icons";
import { motion } from "motion/react";
import type { Variants } from "motion/react";

type CircleQuestionMarkProps = IconProps<keyof typeof animations>;

const animations = {
    default: {
        mark: {
            initial: { y: 0 },
            animate: {
                y: [0, -2, 0, -0.8, 0],
                transition: {
                    duration: 0.6,
                    ease: "easeInOut",
                    times: [0, 0.3, 0.55, 0.75, 1],
                },
            },
        },
    } satisfies Record<string, Variants>,
} as const;

function IconComponent({ size, ...props }: CircleQuestionMarkProps) {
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
            <circle
                cx={12}
                cy={12}
                r={10}
            />
            <motion.g
                variants={variants.mark}
                initial="initial"
                {...animate}
            >
                <path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3" />
                <path d="M12 17h.01" />
            </motion.g>
        </motion.svg>
    );
}

function CircleQuestionMark(props: CircleQuestionMarkProps) {
    return (
        <IconWrapper
            icon={IconComponent}
            {...props}
        />
    );
}

export { CircleQuestionMark as CircleQuestionMarkIcon };
