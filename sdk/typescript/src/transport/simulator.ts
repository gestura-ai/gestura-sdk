/**
 * Simulator transport: connects to the desktop simulator over a WebSocket on
 * this computer, with no Bluetooth. Start it with `--serve 47100`.
 *
 * The simulated device answers the same reads, writes and notifications as
 * the real one, with the same bytes and the same refusals, so code written
 * against this transport needs no change for a ring.
 */

import { MAX_VALUE, type RingTransport } from "../transport.js";

export const DEFAULT_SIMULATOR_URL = "ws://127.0.0.1:47100/link";

type Message =
  | { op: "connected"; name: string; mtu: number; characteristics: { name: string; uuid: string }[] }
  | { op: "refused"; reason: string }
  | { op: "done"; id: number; value?: string }
  | { op: "failed"; id: number; code: number; error: string }
  | { op: "notify"; characteristic: string; value: string }
  | { op: "invalid"; reason: string };

/** The device refused a request, as it would over Bluetooth. */
export class AttError extends Error {
  constructor(
    /** ATT error code, e.g. 0x05 when the link isn't bonded. */
    readonly code: number,
    reason: string,
  ) {
    super(`${reason.replaceAll("_", " ")} (ATT 0x${code.toString(16).padStart(2, "0")})`);
    this.name = "AttError";
  }
}

const toBase64 = (bytes: Uint8Array): string =>
  btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(""));

const fromBase64 = (text: string): Uint8Array =>
  Uint8Array.from(atob(text), (char) => char.charCodeAt(0));

export interface SimulatorTransport extends RingTransport {
  /** The simulated device's name. */
  readonly deviceName: string;
  /** Characteristics it has, as lowercase UUIDs. */
  readonly characteristics: readonly string[];
}

/** Resolves once the simulated device accepts the connection. */
export function connectSimulator(url: string = DEFAULT_SIMULATOR_URL): Promise<SimulatorTransport> {
  return new Promise((resolve, reject) => {
    const socket = new WebSocket(url);
    const waiting = new Map<number, { done(value?: string): void; failed(error: Error): void }>();
    const listeners = new Map<string, Set<(bytes: Uint8Array) => void>>();
    const names = new Map<string, string>();
    let lastId = 0;

    const request = (op: string, uuid: string, value?: Uint8Array): Promise<string | undefined> =>
      new Promise((done, failed) => {
        const characteristic = names.get(uuid.toLowerCase());
        if (characteristic === undefined) {
          failed(new AttError(0x0a, "attribute_not_found"));
          return;
        }
        if (socket.readyState !== WebSocket.OPEN) {
          failed(new Error("the simulator is disconnected"));
          return;
        }
        lastId += 1;
        waiting.set(lastId, { done, failed });
        const encoded = value && { value: toBase64(value) };
        socket.send(JSON.stringify({ op, id: lastId, characteristic, ...encoded }));
      });

    const settle = (id: number) => {
      const request = waiting.get(id);
      waiting.delete(id);
      return request;
    };

    const transport = (hello: Extract<Message, { op: "connected" }>): SimulatorTransport => ({
      deviceName: hello.name,
      characteristics: [...names.keys()],
      maxWriteLength: Math.min(hello.mtu - 3, MAX_VALUE),
      onNotify(uuid, callback) {
        const characteristic = names.get(uuid.toLowerCase());
        // Not every device has every characteristic; this one just stays quiet.
        if (characteristic === undefined) return () => {};
        const callbacks = listeners.get(characteristic) ?? new Set();
        if (callbacks.size === 0) {
          listeners.set(characteristic, callbacks);
          // A refusal (not bonded) means silence, as on a ring.
          request("subscribe", uuid).catch(() => {});
        }
        callbacks.add(callback);
        return () => {
          if (callbacks.delete(callback) && callbacks.size === 0) {
            request("unsubscribe", uuid).catch(() => {});
          }
        };
      },
      async write(uuid, bytes) {
        await request("write", uuid, bytes);
      },
      async read(uuid) {
        return fromBase64((await request("read", uuid)) ?? "");
      },
      disconnect: () =>
        new Promise((closed) => {
          if (socket.readyState === WebSocket.CLOSED) {
            closed();
            return;
          }
          socket.addEventListener("close", () => closed());
          socket.close();
        }),
    });

    socket.addEventListener("message", ({ data }) => {
      const message = JSON.parse(String(data)) as Message;
      switch (message.op) {
        case "connected":
          for (const { name, uuid } of message.characteristics) names.set(uuid.toLowerCase(), name);
          resolve(transport(message));
          break;
        case "refused":
          reject(new Error(message.reason));
          break;
        case "done":
          settle(message.id)?.done(message.value);
          break;
        case "failed":
          settle(message.id)?.failed(new AttError(message.code, message.error));
          break;
        case "notify": {
          const bytes = fromBase64(message.value);
          listeners.get(message.characteristic)?.forEach((callback) => callback(bytes));
          break;
        }
        case "invalid":
          // Only a mismatched simulator version gets here.
          console.warn(`simulator: ${message.reason}`);
          break;
      }
    });
    socket.addEventListener("close", () => {
      const error = new Error(`no simulator at ${url}. Start it with --serve`);
      reject(error);
      waiting.forEach(({ failed }) => failed(new Error("the simulator disconnected")));
      waiting.clear();
    });
  });
}
