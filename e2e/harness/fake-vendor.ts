import { createServer } from "node:http";
import type { IncomingMessage, ServerResponse } from "node:http";
import { json } from "node:stream/consumers";

import { closeServer, listenOnLoopback } from "./loopback-server.ts";
import type { ReplyScript } from "./reply-script.ts";

/** The fields of a Chat Completions request the journeys read. */
export interface ChatRequest {
    readonly model: string;
    readonly stream: boolean;
    readonly messages: readonly {
        readonly role: string;
        readonly content: unknown;
    }[];
}

/**
 * Loopback OpenAI Chat Completions server streaming the scripted reply whose
 * prompt the last user message contains.
 */
export interface FakeVendor {
    /** Base URL of a provider using this vendor. */
    readonly baseUrl: string;
    /** Every chat request received, oldest first. */
    readonly requests: readonly ChatRequest[];
    /** Resolves once a reply has sent everything before gate `name`. */
    waitForGate: (name: string) => Promise<unknown>;
    /** Lets the reply waiting at gate `name`, now or later, continue. */
    releaseGate: (name: string) => void;
    /** Resolves once the client drops a reply waiting at gate `name`. */
    waitForDisconnect: (name: string) => Promise<unknown>;
    close: () => Promise<void>;
}

interface Gate {
    readonly reached: PromiseWithResolvers<null>;
    readonly released: PromiseWithResolvers<null>;
    readonly disconnected: PromiseWithResolvers<null>;
}

export async function startFakeVendor(
    scripts: readonly ReplyScript[],
): Promise<FakeVendor> {
    const requests: ChatRequest[] = [];
    const gates = new Map<string, Gate>(
        scripts
            .flatMap(({ chunks }) => chunks)
            .flatMap(({ gate }) => (gate === undefined ? [] : [gate]))
            .map((name) => [name, createGate()]),
    );
    const gateOf = (name: string): Gate => {
        const gate = gates.get(name);
        if (gate === undefined) {
            throw new Error(`no reply script has a gate named ${name}`);
        }
        return gate;
    };

    const answer = async (
        request: IncomingMessage,
        response: ServerResponse,
    ): Promise<void> => {
        if (request.method !== "POST" || request.url !== CHAT_PATH) {
            response.writeHead(404).end();
            return;
        }
        const chat = await json(request);
        if (!isChatRequest(chat)) {
            response.writeHead(400).end("not a Chat Completions request");
            return;
        }
        requests.push(chat);
        const prompt = JSON.stringify(
            chat.messages.findLast(({ role }) => role === "user")?.content,
        );
        const script = scripts.find((each) => prompt.includes(each.prompt));
        if (script === undefined) {
            response.writeHead(400).end(`no reply script answers ${prompt}`);
            return;
        }
        await streamReply(script, response, gateOf);
    };

    const server = createServer((request, response) => {
        answer(request, response).catch((error: unknown) => {
            response.destroy(
                error instanceof Error ? error : new Error(String(error)),
            );
        });
    });
    const origin = await listenOnLoopback(server);

    return {
        baseUrl: `${origin}/v1`,
        requests,
        waitForGate: (name) => gateOf(name).reached.promise,
        releaseGate: (name) => gateOf(name).released.resolve(null),
        waitForDisconnect: (name) => gateOf(name).disconnected.promise,
        close: () => closeServer(server),
    };
}

const CHAT_PATH = "/v1/chat/completions";

function isChatRequest(value: unknown): value is ChatRequest {
    return (
        typeof value === "object" &&
        value !== null &&
        "model" in value &&
        typeof value.model === "string" &&
        "stream" in value &&
        typeof value.stream === "boolean" &&
        "messages" in value &&
        Array.isArray(value.messages)
    );
}

function createGate(): Gate {
    return {
        reached: Promise.withResolvers<null>(),
        released: Promise.withResolvers<null>(),
        disconnected: Promise.withResolvers<null>(),
    };
}

async function streamReply(
    { chunks, usage }: ReplyScript,
    response: ServerResponse,
    gateOf: (name: string) => Gate,
): Promise<void> {
    const closed = Promise.withResolvers<null>();
    response.once("close", () => closed.resolve(null));
    const send = (payload: object) =>
        response.write(`data: ${JSON.stringify(payload)}\n\n`);

    response.writeHead(200, { "content-type": "text/event-stream" });
    const sendChunks = async ([
        chunk,
        ...rest
    ]: ReplyScript["chunks"]): Promise<void> => {
        if (chunk === undefined) {
            return;
        }
        if (chunk.text !== undefined) {
            send({ choices: [{ index: 0, delta: { content: chunk.text } }] });
        }
        if (chunk.gate !== undefined) {
            const gate = gateOf(chunk.gate);
            gate.reached.resolve(null);
            await Promise.race([gate.released.promise, closed.promise]);
            if (response.destroyed) {
                gate.disconnected.resolve(null);
                return;
            }
        }
        await sendChunks(rest);
    };
    await sendChunks(chunks);
    if (response.destroyed) {
        return;
    }
    send({ choices: [{ index: 0, delta: {}, finish_reason: "stop" }] });
    send({
        choices: [],
        usage: {
            prompt_tokens: usage.inputTokens,
            completion_tokens: usage.outputTokens,
            total_tokens: usage.inputTokens + usage.outputTokens,
        },
    });
    response.end("data: [DONE]\n\n");
}
