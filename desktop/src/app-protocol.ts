import path from "node:path";
import { pathToFileURL } from "node:url";
import { net, protocol } from "electron";

export const APP_ORIGIN = "app://lemma";

const WEB_ROOT = path.join(__dirname, "../../web-dist");

export const registerAppScheme = () => {
    protocol.registerSchemesAsPrivileged([
        { scheme: "app", privileges: { standard: true, secure: true } },
    ]);
};

export const serveApp = () => {
    protocol.handle("app", serveWebFile);
};

export const serveWebFile = (request: Request): Promise<Response> => {
    const parsed = URL.parse(request.url);
    if (
        parsed === null ||
        parsed.protocol !== "app:" ||
        parsed.host !== "lemma"
    ) {
        return Promise.resolve(new Response(null, { status: 404 }));
    }
    let decodedPath: string;
    try {
        decodedPath = decodeURIComponent(parsed.pathname);
    } catch {
        return Promise.resolve(new Response(null, { status: 400 }));
    }
    const file = path.join(WEB_ROOT, decodedPath);
    const relative = path.relative(WEB_ROOT, file);
    if (relative.startsWith("..") || path.isAbsolute(relative)) {
        return Promise.resolve(new Response(null, { status: 404 }));
    }
    const target =
        path.extname(file) === "" ? path.join(WEB_ROOT, "index.html") : file;
    return net.fetch(pathToFileURL(target).href);
};

export const isAppUrl = (url: string): boolean => {
    const target = URL.parse(url);
    return (
        target !== null && target.protocol === "app:" && target.host === "lemma"
    );
};
