# Describing a device

How Gestura software knows what a device is, and how one interface reaches
both the real thing and a simulated one. The code is `crates/gestura-device`.

**Status: proposal.** Nothing here changes a Bluetooth message of protocol
0.3 or 0.4. The one addition to the wire, characteristic C4, is marked and not
ratified.

## The parts

| | What it is |
|---|---|
| **Device file** (`*.device.json`) | Everything about a device: identity, controls, gestures, haptics, power, and how to simulate it. New hardware is a new file |
| **Overlay** (`*.overlay.json`) | Details that aren't public, merged over the device file |
| **Descriptor** | The small public part of the device file, for apps |
| **`DeviceLink`** | Reads, writes, subscribes and disconnects, in bytes. Bluetooth and the simulator each implement it once. Its TypeScript twin is `RingTransport` |
| **`DeviceSession`** | The protocol on top of any link: gestures in, haptics out, settings, state |

Links carry bytes, not gestures, so an app tested against the simulator has
used the real encoding, size limits and refusals.

## How an app recognises a device

1. It reads manufacturer, model and hardware revision from the standard Device
   Information Service (0x180A) and looks them up in `ProfileRegistry`: the
   exact revision first, then any revision of the model.
2. PROPOSED: an unknown device can describe itself on C4.
3. Otherwise it is a plain protocol 0.3 ring, as before.

### PROPOSED: C4, the device descriptor

`E3B742D4-51C9-4F0E-9D26-7A48C1F0B9C4`, read and write, no bond needed.
Optional; the B1 doesn't have it.

Write a chunk number (`u16`, little-endian), then read
`[chunk u16][chunk count u16][up to 508 bytes]`. The chunks join up to the
descriptor as JSON. This is the layout v0.4 uses for target manifests. Readers
ignore keys they don't know.

v0.4 set aside "the next free ordinals after C3" for the target service, so
ratifying this means that block starts later, for example at C8.

## The device file

Unknown keys are errors, so a typo can't pass unnoticed. See
[`b1.device.json`](../crates/gestura-device/devices/b1.device.json), and
[`example-desk-dial.device.json`](../crates/gestura-device/devices/example-desk-dial.device.json)
for a made-up device.

| Key | Meaning |
|---|---|
| `format` | `gestura.device/1` |
| `id` | `vendor.model` in lowercase |
| `name`, `kind` | for people |
| `vendor`, `model`, `hardware_revision`, `firmware_version` | what the Device Information Service reports |
| `example` | `true` for a made-up device |
| `estimated` | the keys whose numbers are guesses |
| `wire` | `protocol_version`; `max_mtu`, 490 to 517, because a state message can't be split; `max_connections`; `self_describing` for C4; `remote_control` if it works as a Bluetooth remote with no app |
| `gestures` | `tap double_tap hold swipe_left swipe_right rotate_cw rotate_ccw`. Each needs a control that can make it |
| `controls` | see below |
| `haptics` | `patterns`, `pattern_ms` each one lasts, `waveform` limits, and `touch_blank_ms`, how long touch is ignored after a buzz |
| `streams` | `c3.v1`, with `rate_hz` and `batch` |
| `recognizer` | thresholds of the simulator's own gesture code; the defaults suit a ring |
| `power` | `source` is `external`, or `battery` with its capacity, voltage curve, loads, limits, `charge` and `haptic_gate` |
| `options` | choices for whoever runs the simulator, such as a size, each with the change it makes |

| Control | Makes | Its own keys |
|---|---|---|
| `touch_pad`, `button` | tap, double tap, hold | |
| `touch_slider` | swipes; with `taps`, taps and holds too | `resolution`, `taps`, `reversed` |
| `encoder` | rotations | `steps_per_turn` |
| `motion` | taps, double taps, rotations | |

Any control can have a `label` and a `place` on a round device.

### Overlays and options

```json
{ "format": "gestura.device-overlay/1", "applies_to": "gestura.b1", "patch": {} }
```

The device file comes first, then overlays in order, then the chosen options,
then the checks. A patch is a JSON merge patch (RFC 7396) with one addition:
lists whose entries all have an `id` merge entry by entry, so a patch can
change one control without repeating the others.

## Why this way

- **Extending the v0.4 target manifest.** A target says what can be done to
  it; a device says what a person can do with it. One type for both would have
  changed the ratified manifest and its hash.
- **HID report descriptors.** Every system reads them, but they have no place
  for haptics, trust, battery limits or a waveform. The ring still offers HID
  beside this.
- **W3C Thing Description, Matter.** Made for networks of appliances. Far
  larger than a ring needs, with no gesture or haptic vocabulary.
- **A seam at gestures.** Simpler to simulate, but the simulator would skip
  the encoding and the limits it exists to test.
