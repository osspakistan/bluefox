/**
 * Dedicated Web Worker entry point for `@bluefox/convert`.
 *
 * Consumers using Vite or similar bundlers can spawn workers cleanly with:
 *
 * ```ts
 * new Worker(new URL("@bluefox/convert/worker", import.meta.url), {
 *   type: "module",
 * });
 * ```
 */
import "@bluefox/core/worker";
