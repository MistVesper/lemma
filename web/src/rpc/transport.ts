import type { Interceptor } from "@connectrpc/connect";
import { createConnectTransport } from "@connectrpc/connect-web";

import { getPlatform } from "@/platform/platform";

const platform = getPlatform();

const bearerInterceptor =
    (token: string): Interceptor =>
    (next) =>
    (req) => {
        req.header.set("Authorization", `Bearer ${token}`);
        return next(req);
    };

export const transport = createConnectTransport({
    baseUrl: platform.baseUrl,
    fetch: (input, init) => globalThis.fetch(input, init),
    interceptors:
        platform.token === null ? [] : [bearerInterceptor(platform.token)],
});
