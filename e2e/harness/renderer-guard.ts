import type { BrowserContext } from "@playwright/test";

const LOOPBACK_HOSTS = new Set(["127.0.0.1", "localhost"]);
const NETWORK_PROTOCOLS = new Set(["http:", "https:", "ws:", "wss:"]);

/**
 * Aborts every request of a page in `context` to a host other than loopback and
 * returns the URLs of the aborted requests, which grow as pages run.
 */
export async function blockExternalRequests(
    context: BrowserContext,
): Promise<readonly string[]> {
    const blocked: string[] = [];
    await context.route(isExternal, async (route) => {
        blocked.push(route.request().url());
        await route.abort();
    });
    return blocked;
}

function isExternal({ protocol, hostname }: URL): boolean {
    return NETWORK_PROTOCOLS.has(protocol) && !LOOPBACK_HOSTS.has(hostname);
}
