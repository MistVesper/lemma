import type { Server } from "node:http";

/** Starts `server` on a free port of `127.0.0.1` and returns its origin. */
export async function listenOnLoopback(server: Server): Promise<string> {
    const listening = Promise.withResolvers<null>();
    server.once("error", listening.reject);
    server.listen(0, "127.0.0.1", () => listening.resolve(null));
    await listening.promise;
    const address = server.address();
    if (address === null || typeof address === "string") {
        throw new Error("the loopback server has no TCP address");
    }
    return `http://127.0.0.1:${address.port}`;
}

/** Stops `server`, dropping the connections still open. */
export async function closeServer(server: Server): Promise<void> {
    const closed = Promise.withResolvers<null>();
    server.close(() => closed.resolve(null));
    server.closeAllConnections();
    await closed.promise;
}
