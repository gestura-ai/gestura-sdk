/**
 * The SDK against the real simulator. Needs its program:
 *   GESTURA_SIMULATOR=path/to/haptic-harmony-simulation npm test
 * Skipped without it.
 */

import { type ChildProcess, spawn } from "node:child_process";
import { afterEach, describe, expect, it } from "vitest";
import { GesturaRing, type RingTransport } from "./index.js";
import { AttError, connectSimulator } from "./transport/simulator.js";

const program = process.env["GESTURA_SIMULATOR"];
const running: ChildProcess[] = [];

/** Starts a simulated device and returns its address, `127.0.0.1:<port>`. */
function simulate(device: string): Promise<string> {
  const child = spawn(program!, ["--device", device, "--mode", "headless", "--no-bluetooth", "--serve", "0"]);
  running.push(child);
  return new Promise((resolve, reject) => {
    let log = "";
    child.stderr.on("data", (text: Buffer) => {
      log += text.toString();
      const address = /ws:\/\/(127\.0\.0\.1:\d+)\/link/.exec(log)?.[1];
      if (address) resolve(address);
    });
    child.on("exit", () => reject(new Error(log)));
  });
}

/** Has the wearer make a gesture. */
async function gesture(address: string, name: string): Promise<void> {
  const socket = new WebSocket(`ws://${address}/control`);
  await new Promise((open) => socket.addEventListener("open", open));
  socket.send(JSON.stringify({ id: 1, do: "gesture", gesture: name }));
  await new Promise<void>((done) => {
    socket.addEventListener("message", ({ data }) => {
      if (JSON.parse(String(data)).id === 1) done();
    });
  });
  socket.close();
}

const next = <T>(ring: GesturaRing, event: string): Promise<T> =>
  new Promise((resolve) => {
    ring.addEventListener(event as "tap", (e) => resolve(e.detail as T), { once: true });
  });

afterEach(() => {
  for (const child of running.splice(0)) child.kill();
});

describe.skipIf(!program)("a simulated device", () => {
  it.each(["b1", "desk_dial"])("%s: gestures in, haptics out, settings kept", async (device) => {
    const address = await simulate(device);
    const transport = await connectSimulator(`ws://${address}/link`);
    const ring = await GesturaRing.open({ transport });

    const turned = next<{ label: string }>(ring, "gesture");
    await gesture(address, "rotate_cw");
    expect((await turned).label).toBe("rotate_cw");

    const acked = next<{ sequence: number; status: string }>(ring, "ack");
    const sequence = await ring.sendHaptic("tick");
    expect(await acked).toMatchObject({ sequence: Number(sequence), status: "ok" });

    await ring.takeOverHid();
    const config = await transport.read(ring.ringUuids.config);
    expect(config[3]).toBe(0);
    await ring.close();
  });

  it("streams the ring's raw sensors", async () => {
    const transport = await connectSimulator(`ws://${await simulate("b1")}/link`);
    const ring = await GesturaRing.open({ transport });
    const frame = next<{ samples: unknown[] }>(ring, "sensorframe");
    await ring.enableSensorStream(true);
    expect((await frame).samples).toHaveLength(20);
    await ring.close();
  });

  it("plays the ring's longest waveform", async () => {
    const transport = await connectSimulator(`ws://${await simulate("b1")}/link`);
    const ring = await GesturaRing.open({ transport });
    const acked = next<{ sequence: number; status: string }>(ring, "ack");
    const sequence = await ring.sendWaveform(new Int16Array(1024).fill(900));
    expect(await acked).toEqual({ sequence: Number(sequence), status: "ok", reason: null });
    // In one write it can't arrive, on the simulator as on the ring.
    await expect(transport.write(ring.ringUuids.hapticCommand, new Uint8Array(3000).fill(0x7b))).rejects.toMatchObject({
      code: 0x0d,
    });
    await ring.close();
  });

  it("says no the way the device does", async () => {
    const address = await simulate("desk_dial");
    const transport: RingTransport = await connectSimulator(`ws://${address}/link`);
    const { ringUuids } = await GesturaRing.open({ transport });
    await expect(transport.read(ringUuids.batteryLevel)).rejects.toMatchObject({ code: 0x0a });
    await expect(transport.write(ringUuids.config, new Uint8Array(9))).rejects.toBeInstanceOf(AttError);
    await transport.disconnect();
  });
});

it("says so when there is no simulator", async () => {
  await expect(connectSimulator("ws://127.0.0.1:9/link")).rejects.toThrow("no simulator");
});
