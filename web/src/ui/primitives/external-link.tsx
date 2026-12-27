import type { ComponentProps } from "react";

/** Link to another site, opened in a new tab without a referrer. */
function ExternalLink({
    children,
    ...props
}: ComponentProps<"a"> & { href: string }) {
    return (
        <a
            data-slot="external-link"
            target="_blank"
            rel="noreferrer"
            {...props}
        >
            {children}
        </a>
    );
}

export { ExternalLink };
