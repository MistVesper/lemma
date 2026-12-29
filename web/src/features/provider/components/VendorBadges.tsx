import type { ParseKeys } from "i18next";
import type { ComponentProps } from "react";
import { useTranslation } from "react-i18next";

import { Badge } from "@/ui/primitives/badge";

const VENDOR_TAGS: Readonly<
    Record<
        string,
        {
            label: ParseKeys;
            tone: NonNullable<ComponentProps<typeof Badge>["tone"]>;
        }
    >
> = {
    openai: { label: "provider.vendorOpenai", tone: "openai" },
    deepseek: { label: "provider.vendorDeepseek", tone: "deepseek" },
    glm: { label: "provider.vendorGlm", tone: "glm" },
    kimi: { label: "provider.vendorKimi", tone: "kimi" },
    qwen: { label: "provider.vendorQwen", tone: "qwen" },
    generic: { label: "provider.vendorGeneric", tone: "warning" },
    legacy: { label: "provider.vendorLegacy", tone: "warning" },
};

/**
 * Tinted badges naming the vendors that implement a parameter outside the API
 * format's baseline specification.
 */
export function VendorBadges({ vendors }: { vendors: readonly string[] }) {
    const { t } = useTranslation();
    return vendors.flatMap((vendor) => {
        const tag = VENDOR_TAGS[vendor];
        return tag === undefined
            ? []
            : [
                  <Badge
                      key={vendor}
                      tone={tag.tone}
                  >
                      {t(tag.label)}
                  </Badge>,
              ];
    });
}
