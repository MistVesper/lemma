import {
    getVariants,
    IconWrapper,
    useAnimateIconContext,
} from "@animate-ui/react/icons";
import type { IconProps } from "@animate-ui/react/icons";
import { motion } from "motion/react";
import type { Variants } from "motion/react";

type MicProps = IconProps<keyof typeof animations>;

const animations = {
    default: {
        group: {},
        capsule: {
            initial: { x: 0 },
            animate: {
                x: [0, -0.4, 0.4, -0.4, 0.4, -0.2, 0.2, 0],
                transition: { duration: 0.6, ease: "easeInOut" },
            },
        },
    } satisfies Record<string, Variants>,
} as const;

function IconComponent({ size, ...props }: MicProps) {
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
            <motion.g
                variants={variants.group}
                initial="initial"
                {...animate}
            >
                <motion.rect
                    x={9}
                    y={2}
                    width={6}
                    height={13}
                    rx={3}
                    variants={variants.capsule}
                    initial="initial"
                    {...animate}
                />
                <path d="M19 10v2a7 7 0 0 1-14 0v-2" />
                <path d="M12 19v3" />
            </motion.g>
        </motion.svg>
    );
}

function Mic(props: MicProps) {
    return (
        <IconWrapper
            icon={IconComponent}
            {...props}
        />
    );
}

export { Mic as MicIcon };
