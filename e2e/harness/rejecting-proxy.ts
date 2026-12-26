import { createServer } from "node:http";

import { closeServer, listenOnLoopback } from "./loopback-server.ts";

/** Loopback HTTP and HTTPS proxy that answers every request with 403. */
export interface RejectingProxy {
    readonly url: string;
    /** `host:port` of every request a client tried to send through the proxy. */
    readonly attemptedHosts: readonly string[];
    close: () => Promise<void>;
}

export async function startRejectingProxy(): Promise<RejectingProxy> {
    const attemptedHosts: string[] = [];
    const server = createServer((request, response) => {
        const target = URL.parse(request.url ?? "");
        attemptedHosts.push(
            target === null
                ? String(request.url)
                : `${target.hostname}:${target.port === "" ? "80" : target.port}`,
        );
        response.writeHead(403).end();
    });
    server.on("connect", (request, socket) => {
        attemptedHosts.push(String(request.url));
        socket.on("error", () => {
            socket.destroy();
        });
        socket.end("HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\n\r\n");
    });
    const url = await listenOnLoopback(server);
    return { url, attemptedHosts, close: () => closeServer(server) };
}

const PROXY_VARIABLE = /^(?:https?|all|no)_proxy$/iu;
const LEMMA_VARIABLE = /^(?:LEMMA_\w+|RUST_LOG)$/iu;

/**
 * The environment of this process for a Lemma host whose non-loopback requests
 * go to the proxy at `proxyUrl`, without the Lemma settings of the developer.
 */
export function isolatedEnvironment(proxyUrl: string): Record<string, string> {
    const inherited = Object.entries(process.env).filter(
        (entry): entry is [string, string] =>
            entry[1] !== undefined &&
            !PROXY_VARIABLE.test(entry[0]) &&
            !LEMMA_VARIABLE.test(entry[0]),
    );
    return {
        ...Object.fromEntries(inherited),
        HTTP_PROXY: proxyUrl,
        HTTPS_PROXY: proxyUrl,
        NO_PROXY: "127.0.0.1,localhost",
    };
}
