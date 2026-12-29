import "react";

declare module "react" {
    interface CSSProperties {
        // oxlint-disable-next-line typescript/consistent-indexed-object-style -- TypeScript module augmentation requires an interface to merge with React.CSSProperties
        [property: `--${string}`]: string | number | undefined;
    }
}
