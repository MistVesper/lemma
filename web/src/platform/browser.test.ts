import { afterEach, expect, it, vi } from "vitest";

import { BrowserAdapter } from "./browser";

class FakeSocket extends EventTarget {
    static readonly opened: FakeSocket[] = [];
    readonly sent: string[] = [];
    readonly url: string;

    constructor(url: string) {
        super();
        this.url = url;
        FakeSocket.opened.push(this);
    }

    send(line: string): void {
        this.sent.push(line);
    }
}

const openChannel = () => {
    vi.stubGlobal("WebSocket", FakeSocket);
    const lines: string[] = [];
    const onClose = vi.fn<() => void>();
    const opening = new BrowserAdapter().openChannel({
        onLine: (line) => {
            lines.push(line);
        },
        onClose,
    });
    const socket = FakeSocket.opened.at(-1);
    if (socket === undefined) {
        throw new Error("no socket was opened");
    }
    return { opening, socket, lines, onClose };
};

afterEach(() => {
    vi.unstubAllGlobals();
});

it("offers no desktop capabilities", () => {
    const adapter = new BrowserAdapter();

    expect(adapter.directoryPicker).toBeNull();
    expect(adapter.titlebarHeight).toBe(0);
    adapter.window.setTitleBar({ theme: "light", surface: "sidebar" });
    adapter.window.toggleMaximize();
});

it("carries lines over the WebSocket of the host that serves the page", async () => {
    const { opening, socket, lines, onClose } = openChannel();
    socket.dispatchEvent(new Event("open"));

    const channel = await opening;
    channel.send("request");
    socket.dispatchEvent(new MessageEvent("message", { data: "answer" }));

    expect(socket.url).toBe(`ws://${location.host}/rpc`);
    expect(socket.sent).toEqual(["request"]);
    expect(lines).toEqual(["answer"]);
    expect(onClose).not.toHaveBeenCalled();
    socket.dispatchEvent(new Event("close"));
    expect(onClose).toHaveBeenCalledOnce();
});

it("uses an encrypted WebSocket on an HTTPS page", () => {
    vi.stubGlobal("location", { protocol: "https:", host: "lemma.example" });

    const { socket } = openChannel();

    expect(socket.url).toBe("wss://lemma.example/rpc");
});

it("reports a WebSocket that cannot open", () => {
    const { socket, onClose } = openChannel();

    socket.dispatchEvent(new Event("close"));

    expect(onClose).toHaveBeenCalledOnce();
});
