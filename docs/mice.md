# ATK mouse compatibility

## Blazing Sky X1 (Holtek, Linux)

The X1 (`373b:10d8`) and its 8K Nano receiver (`373b:1178`) use USB interface 02, not the Compx protocol. Glisse scans for both automatically and checks the paired model before applying changes. The RPM and DEB include the access rule. Reconnect the mouse or receiver after installation.

Wired readouts were captured on firmware 1.22. DPI, polling rate, lift-off distance, sensor options, debounce and sleep settings are supported experimentally. Button remapping, macros, profile switching and pairing are not supported on this variant.

## Compx

Glisse recognizes these Compx models from ATK HUB 3.2.38. The **A9 Pro Max** (firmware 2.01) is the only one tested on Linux hardware, for reads over USB and 2.4 GHz. Windows support has not been tested with a physical mouse. All writes and the other models have only been tested in simulation.

Connect the cable and check your USB ID with `lsusb` on Linux or **Device Manager → Properties → Details → Hardware IDs** on Windows. A receiver has its own ID, so Glisse asks the paired mouse for its model (CID/MID). Run `glisse --status` to check without changing anything.

The catalog covers 122 Compx hardware IDs, including revisions with the same product name. Available [controls](features.md) depend on the exact model, firmware, connection and readable device records. Bluetooth and NearLink aren't supported.

| Mouse | Sensor | Wired USB ID | CID/MID |
| --- | --- | --- | --- |
| A9 | PAW3395SE | `373b:1157` | `2/99` |
| A9 Air | PAW3950 Ultra | `373b:120a` | `1/21` |
| A9 Air + | PAW3955 Master | `373b:127f`, `373b:1293` | `1/40`, `1/54` |
| A9 MAG | PAW3955 Master | `373b:1340` | `2/134` |
| A9 Mini | PAW3950 Ultra | `373b:1256`, `373b:125a` | `1/27`, `1/28` |
| A9 Mini + | PAW3955 Master | `373b:1269`, `373b:128e` | `1/31`, `1/52` |
| A9 Mini Sprigatito Edition | PAW3955 Master | `373b:133b` | `1/91` |
| A9 NB | PAW3395SE | `373b:1245` | `2/120` |
| A9 NB Ultra | PAW3950 Ultra | `373b:11f3` | `2/115` |
| A9 NB Ultra + | PAW3955 Master | `373b:12ab` | `2/129` |
| A9 NK | PAW3395SE | `373b:1116` | `2/84` |
| A9 Plus NK | PAW3395 | `373b:1115` | `2/83` |
| A9 Pro Max | PAW3395 Ultra | `373b:1117` | `2/85` |
| A9 SE NK | PAW3311 | `373b:1135` | `2/88` |
| A9 Ultimate | PAW3950 Ultra | `373b:11b6` | `1/3` |
| A9 Ultimate + | PAW3955 Master | `373b:127e`, `373b:1292` | `1/39`, `1/53` |
| A9 Ultimate Silent | PAW3955 Master | `373b:12b3` | `1/75` |
| A9 Ultra | PAW3950 Ultra | `373b:1119` | `2/87` |
| A9 Ultra Max 2.0 | PAW3395 Ultra | `373b:11dd` | `1/6` |
| A9 Ultra Max 2.0 | PAW3950 Ultra | `373b:126f` | `1/38` |
| A9 Ultra Max 2.0 Tri-Mode | PAW3395 Ultra | `373b:11f2` | `1/15` |
| A9 Ultra Max 2.0 Tri-Mode | PAW3950 Ultra | `373b:1270` | `1/37` |
| A9 Wireless Charging | PAW3955 Master | `373b:12c6` | `1/71` |
| A9 X | PAW3395SE | `373b:11a0` | `2/107` |
| Arc 01 Ultimate+ | PAW3955 Master | `373b:12f7` | `1/80` |
| Dragonfly F1 MOBA | PAW3395 | `3554:f506` | `2/5`, `2/6`, `2/33`, `2/106` |
| Dragonfly F1 Pro | PAW3395 | `3554:f502` | `2/1`, `2/2`, `2/104` |
| Dragonfly F1 Pro Max | PAW3395 | `3554:f506` | `2/3`, `2/4`, `2/105` |
| Dragonfly F1 Pro Max Elden | PAW3395 | `3554:f506` | `2/48` |
| Dragonfly F1 Pro Max JOJO | PAW3395 | `3554:f506` | `2/52` |
| Dragonfly F1S | PAW3395 | `3554:f50a` | `2/19`, `2/20` |
| Duckbill Extreme | PAW3950 Ultra | `373b:1230` | `1/25` |
| Duckbill Ultra | PAW3950 Ultra | `373b:11a6` | `1/2` |
| F1 Extreme | PAW3950 Ultra | `373b:1045` | `2/50` |
| F1 Extreme 2.0 | PAW3950 Ultra | `373b:11e3` | `1/7` |
| F1 Leviatan | PAW3950 Ultra | `373b:105b` | `2/56` |
| F1 Leviatan 2.0 | PAW3950 Ultra | `373b:11f0` | `1/13` |
| F1 Pro | PAW3950 | `373b:1014` | `2/36` |
| F1 Pro Max | PAW3950 | `373b:1015` | `2/37` |
| F1 Ultimate | PAW3950 Ultra | `373b:102e` | `2/42` |
| F1 Ultimate 2.0 | PAW3950 Ultra | `373b:11e4` | `1/8` |
| F1 Ultimate 2.0 + | PAW3955 Master | `373b:129c` | `1/59` |
| F1 Ultra | PAW3950 Ultra | `373b:103c` | `2/45` |
| F1 Ultra Max 2.0 | PAW3395 Ultra | `373b:11ed` | `1/12` |
| F1 Ultra Max 2.0 | PAW3950 Ultra | `373b:126e` | `1/33` |
| F1 V3 Extreme + | PAW3955 Master | `373b:129b` | `1/58` |
| F1 V3 Leviatan + | PAW3955 Master | `373b:129d` | `1/60` |
| F1 V3 Pikachu Edition | PAW3955 Master | `373b:132a` | `1/90` |
| F1 V3 Ultimate | PAW3950 Ultra | `373b:12fa` | `1/85` |
| F1 V3 Ultimate + | PAW3955 Master | `373b:12a7`, `373b:12a8`, `373b:12a9` | `1/62`, `1/63`, `1/64` |
| Fierce X | PAW3950 Ultra | `373b:1030` | `2/44` |
| Ghost Extreme | PAW3950 Ultra | `373b:120d` | `1/23` |
| Ghost Extreme + | PAW3955 Master | `373b:128a` | `1/48` |
| Ghost Ultimate | PAW3950 Ultra | `373b:120e` | `1/24` |
| Ghost Ultimate + | PAW3955 Master | `373b:128b` | `1/49` |
| Phantom Extreme | PAW3955 Master | `373b:1266` | `1/30` |
| Phantom Ultimate | PAW3955 Master | `373b:1296` | `1/55` |
| U2 | PAW3395SE | `373b:11aa` | `2/109` |
| U2 Mini | PAW3950 | `373b:1086` | `2/64` |
| U2 Mini 2.0 | PAW3950 Ultra | `373b:11f6` | `1/17` |
| U2 Mini 2.0 + | PAW3955 Master | `373b:128d` | `1/51` |
| U2 NK | PAW3395SE | `373b:110e` | `2/79` |
| U2 Plus NK | PAW3395 | `373b:110d` | `2/78` |
| U2 Plus NK | PAW3950 Ultra | `373b:126c` | `2/124` |
| U2 Pro Max | PAW3395 Ultra | `373b:1158` | `2/100` |
| U2 Pro Max | PAW3950 Ultra | `373b:126d` | `2/128` |
| U2 SE NK | PAW3311 | `373b:1149` | `2/92` |
| U2 Ultimate | PAW3950 Ultra | `373b:1087` | `2/65` |
| U2 Ultimate 2.0 | PAW3950 Ultra | `373b:11f5` | `1/16` |
| U2 Ultimate 2.0 + | PAW3955 Master | `373b:128c` | `1/50` |
| U2 Ultra | PAW3950 | `373b:10ac` | `2/66` |
| U2 Ultra Max 2.0 | PAW3395 Ultra | `373b:11f7` | `1/18` |
| X1 Air + | PAW3955 Master | `373b:127c`, `373b:12a2` | `1/42`, `1/61` |
| X1 Extreme | PAW3950 Ultra | `373b:10e9` | `2/70` |
| X1 Extreme 2.0 | PAW3950 Ultra | `373b:11e5` | `1/9` |
| X1 Extreme 2.0 + | PAW3955 Master | `373b:1285` | `1/45` |
| X1 Extreme GT | PAW3950 Ultra | `373b:120b` | `1/22` |
| X1 Lite | PAW3395 | `373b:113e` | `2/89` |
| X1 MAG | PAW3955 Master | `373b:1341` | `2/135` |
| X1 Pro | PAW3950 | `373b:1016` | `2/38` |
| X1 Pro Max | PAW3950 | `373b:1017` | `2/39` |
| X1 S NK | PAW3395 | `373b:1106` | `2/76` |
| X1 S NK | PAW3950 Ultra | `373b:131a` | `2/132` |
| X1 SE NK | PAW3395SE | `373b:1107` | `2/77` |
| X1 Ultimate | PAW3950 Ultra | `373b:103d` | `2/46` |
| X1 Ultimate 2.0 | PAW3950 Ultra | `373b:11e7` | `1/10` |
| X1 Ultimate 2.0 + | PAW3955 Master | `373b:1286` | `1/46` |
| X1 Ultimate 2.0 Silent | PAW3955 Master | `373b:12b4` | `1/76` |
| X1 Ultra | PAW3950 Ultra | `373b:102f` | `2/43` |
| X1 Ultra Max 2.0 | PAW3395 Ultra | `373b:11ec` | `1/11` |
| X1 Ultra Max 2.0 | PAW3950 Ultra | `373b:1274` | `1/32` |
| X1 Ultra Max 2.0 | PAW3950DM | `373b:12ff` | `1/87` |
| X1E | PAW3395SE | `373b:113f` | `2/90` |
| Y9 NK | PAW3395SE | `373b:115c` | `2/97` |
| Y9 Plus NK | PAW3395 | `373b:115b` | `2/96` |
| Y9 Pro Max | PAW3950 | `373b:10fd` | `2/108` |
| Y9 SE NK | PAW3311 | `373b:115d` | `2/98` |
| Y9 Ultimate | PAW3950 Ultra | `373b:11cf` | `1/5` |
| Y9 Ultimate + | PAW3955 Master | `373b:12af` | `1/66` |
| Z1 Pro | PAW3950 | `373b:1018` | `2/40` |
| Z1 Pro Max | PAW3950 | `373b:1019` | `2/41` |
| Z1 Ultimate 2.0 | PAW3950 Ultra | `373b:1201` | `1/19` |
| Z1 Ultimate 2.0 + | PAW3955 Master | `373b:12b0` | `1/67` |
| Z1 Ultra | PAW3950 Ultra | `373b:104a` | `2/53` |
| Zero | PAW3950 Ultra | `373b:124e` | `1/26` |
| Zero EX | PAW3950 Ultra | `373b:11cc` | `1/4` |
| Zero EX + | PAW3955 Master | `373b:1289` | `1/47` |

## Receivers

The receiver must expose the Compx configuration interface and be paired with a listed mouse.

- `3554` vendor: `f503`, `f505`, `f50b`, `f58a`, `f58d`, `f58e`.
- `373b` vendor: `101a`, `101b`, `1031`, `1085`, `10c9`, `111a`, `111b`, `1159`, `115e`, `11a7`, `11a9`, `11c8`, `11cd`, `11ce`, `11d8`, `11d9`, `11f4`, `11fd`, `11fe`, `1246`, `1278`, `1279`, `127a`, `12cc`, `12da`, `12e9`, `1303`, `1342`.
