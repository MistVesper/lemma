const BASE_DELAY_MS = 500;
const MAX_DELAY_MS = 10_000;

/**
 * The wait before a stream reconnects after `failures` consecutive failures,
 * counted from 1: 500 ms for the first failure, doubling per failure, capped at
 * 10 s.
 */
export function reconnectDelayMs(failures: number): number {
    return Math.min(BASE_DELAY_MS * 2 ** (failures - 1), MAX_DELAY_MS);
}
