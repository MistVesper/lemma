import { cva } from "class-variance-authority";
import type { VariantProps } from "class-variance-authority";
import XIcon from "lucide-react/icons/x";
import type { ComponentProps, ReactNode } from "react";

import { cn } from "@/ui/lib/cn";

const badgeVariants = cva(
    "inline-flex max-w-full min-w-0 items-center gap-1 rounded-sm px-1.5 py-0.5 text-caption",
    {
        variants: {
            tone: {
                neutral: "bg-fill text-text-secondary",
                warning: "bg-warning/10 text-warning",
                openai: "bg-vendor-openai/10 text-vendor-openai",
                deepseek: "bg-vendor-deepseek/10 text-vendor-deepseek",
                glm: "bg-vendor-glm/10 text-vendor-glm",
                kimi: "bg-vendor-kimi/10 text-vendor-kimi",
                qwen: "bg-vendor-qwen/10 text-vendor-qwen",
            },
            mono: { true: "font-mono font-normal", false: "font-medium" },
        },
        defaultVariants: { tone: "neutral", mono: false },
    },
);

type BadgeRemoval =
    | { onRemove: () => void; removeLabel: string }
    | { onRemove?: undefined; removeLabel?: undefined };

/**
 * Compact borderless tag. `mono` renders a code identifier, `icon` precedes the
 * text, and `onRemove` adds a button named `removeLabel` at the end.
 */
function Badge({
    className,
    tone,
    mono = false,
    icon,
    onRemove,
    removeLabel,
    children,
    ...props
}: ComponentProps<"span"> &
    VariantProps<typeof badgeVariants> &
    BadgeRemoval & { icon?: ReactNode }) {
    const Content = mono === true ? "code" : "span";
    return (
        <span
            data-slot="badge"
            className={cn(
                badgeVariants({ tone, mono }),
                onRemove !== undefined && "pr-0.5",
                className,
            )}
            {...props}
        >
            {icon}
            <Content className="min-w-0 truncate font-[inherit]">
                {children}
            </Content>
            {onRemove !== undefined && (
                <button
                    type="button"
                    aria-label={removeLabel}
                    onClick={onRemove}
                    className="inline-flex shrink-0 cursor-pointer rounded-sm p-0.5 text-text-secondary transition-colors duration-fast ease-enter hover:bg-selected hover:text-text focus-visible:bg-selected focus-visible:text-text focus-visible:outline-hidden contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid"
                >
                    <XIcon
                        aria-hidden="true"
                        className="size-3"
                    />
                </button>
            )}
        </span>
    );
}

export { Badge };
