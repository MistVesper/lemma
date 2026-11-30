import zlib from "node:zlib";

/** Encodes a raw RGBA pixel buffer into a standard PNG file buffer. */
export function encodePng(
    width: number,
    height: number,
    rgba: Uint8Array,
): Buffer {
    const stride = width * 4 + 1;
    const raw = Buffer.alloc(stride * height);
    for (let y = 0; y < height; y++) {
        raw[y * stride] = 0;
        raw.set(
            rgba.subarray(y * width * 4, (y + 1) * width * 4),
            y * stride + 1,
        );
    }
    const ihdr = Buffer.alloc(13);
    ihdr.writeUInt32BE(width, 0);
    ihdr.writeUInt32BE(height, 4);
    ihdr[8] = 8;
    ihdr[9] = 6;

    const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
    const idat = zlib.deflateSync(raw, { level: 9 });
    return Buffer.concat([
        sig,
        pngChunk("IHDR", ihdr),
        pngChunk("IDAT", idat),
        pngChunk("IEND", Buffer.alloc(0)),
    ]);
}

/** Packs PNG frames (`16..256`) into a Windows `.ico` binary buffer. */
export function encodeIco(
    frames: readonly { size: number; png: Buffer }[],
): Buffer {
    const header = Buffer.alloc(6 + frames.length * 16);
    header.writeUInt16LE(0, 0);
    header.writeUInt16LE(1, 2);
    header.writeUInt16LE(frames.length, 4);

    let offset = header.length;
    frames.forEach((frame, i) => {
        const base = 6 + i * 16;
        header[base] = frame.size >= 256 ? 0 : frame.size;
        header[base + 1] = frame.size >= 256 ? 0 : frame.size;
        header[base + 2] = 0;
        header[base + 3] = 0;
        header.writeUInt16LE(1, base + 4);
        header.writeUInt16LE(32, base + 6);
        header.writeUInt32LE(frame.png.length, base + 8);
        header.writeUInt32LE(offset, base + 12);
        offset += frame.png.length;
    });
    return Buffer.concat([header, ...frames.map((f) => f.png)]);
}

/** Packs PNG frames into a macOS `.icns` container buffer. */
export function encodeIcns(
    frames: readonly { type: string; png: Buffer }[],
): Buffer {
    const chunks = frames.map(({ type, png }) => {
        const head = Buffer.alloc(8);
        head.write(type, 0, 4, "ascii");
        head.writeUInt32BE(png.length + 8, 4);
        return Buffer.concat([head, png]);
    });
    const totalLen = 8 + chunks.reduce((acc, c) => acc + c.length, 0);
    const fileHead = Buffer.alloc(8);
    fileHead.write("icns", 0, 4, "ascii");
    fileHead.writeUInt32BE(totalLen, 4);
    return Buffer.concat([fileHead, ...chunks]);
}

const CRC_TABLE = (() => {
    const table = new Uint32Array(256);
    for (let n = 0; n < 256; n++) {
        let c = n;
        for (let k = 0; k < 8; k++) {
            c = (c & 1) === 0 ? c >>> 1 : 0xedb88320 ^ (c >>> 1);
        }
        table[n] = c >>> 0;
    }
    return table;
})();

function crc32(buf: Buffer): number {
    let crc = 0xffffffff;
    for (const byte of buf) {
        crc = ((CRC_TABLE[(crc ^ byte) & 0xff] ?? 0) ^ (crc >>> 8)) >>> 0;
    }
    return (crc ^ 0xffffffff) >>> 0;
}

function pngChunk(type: string, data: Buffer): Buffer {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length, 0);
    const typeAndData = Buffer.concat([Buffer.from(type, "ascii"), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(typeAndData), 0);
    return Buffer.concat([len, typeAndData, crc]);
}
