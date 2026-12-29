use super::*;

struct Sim {
    memory: [u8; 7168],
    model: [u8; 2],
    link: u8,
    firmware: [u8; 3],
    battery: [u8; 2],
    profile: u8,
    switch_during_read: bool,
    range: [u8; 10],
    online: bool,
    ignore_writes: bool,
    writes: Vec<u16>,
    requests: Vec<Frame>,
}

impl Sim {
    fn new() -> Self {
        let mut memory = [0xff; 7168];
        memory[..20].copy_from_slice(&[
            16, 69, 2, 83, 0, 85, 0, 85, 0, 85, 1, 84, 7, 7, 0, 71, 25, 25, 0, 35,
        ]);
        for (i, rgb) in [
            [74, 160, 253],
            [81, 209, 157],
            [227, 117, 44],
            [181, 111, 252],
            [253, 76, 80],
            [32, 222, 243],
            [205, 96, 188],
            [234, 237, 244],
        ]
        .into_iter()
        .enumerate()
        {
            memory[44 + i * 4..48 + i * 4].copy_from_slice(&record(rgb));
        }
        memory[96..120].copy_from_slice(&[
            1, 1, 0, 83, 1, 2, 0, 82, 1, 4, 0, 80, 1, 8, 0, 76, 1, 16, 0, 68, 2, 1, 0, 82,
        ]);
        memory[169..179].copy_from_slice(&[8, 77, 1, 84, 6, 79, 0, 85, 0, 85]);
        memory[181..187].copy_from_slice(&[0, 85, 6, 79, 0, 85]);
        memory[189..193].copy_from_slice(&[0, 85, 0, 85]);
        Self {
            memory,
            model: [2, 85],
            link: 5,
            firmware: [2, 1, 0],
            battery: [55, 1],
            profile: 0,
            switch_during_read: false,
            range: [0; 10],
            online: true,
            ignore_writes: false,
            writes: vec![],
            requests: vec![],
        }
    }

    fn for_model(model: Model) -> Self {
        let mut bus = Self::new();
        bus.model = model.id;
        match model.sensor {
            Sensor::Paw3311 | Sensor::Paw3395Se => {
                bus.memory[12..16].copy_from_slice(&record([9, 9, 0]));
                bus.memory[16..20].copy_from_slice(&record([30, 30, 0]));
            }
            Sensor::Paw3950Ultra => {
                bus.memory[12..16].copy_from_slice(&record([39, 39, 0]));
                bus.memory[16..20].copy_from_slice(&record([129, 129, 0]));
            }
            Sensor::Paw3955Master => {
                bus.memory[6912..6924]
                    .copy_from_slice(&[143, 1, 143, 1, 0, 53, 19, 5, 19, 5, 0, 37]);
                bus.memory[12..20].fill(0xff);
            }
            _ => (),
        }
        if model.id == [2, 38] {
            bus.memory[76..84].copy_from_slice([2, 128, 3, 1].map(pair).as_flattened());
        }
        if model.button_count() == 5 {
            bus.memory[116..120].fill(0xff);
        }
        if model.sensor.lift_count() == 0 {
            bus.memory[10..12].fill(0xff);
        }
        bus
    }

    fn mutations(&self) -> Vec<Frame> {
        self.requests
            .iter()
            .copied()
            .filter(|p| matches!(p[1], WRITE | SET_PROFILE | 0x16))
            .collect()
    }
}

impl Mouse {
    pub(crate) fn simulated() -> Self {
        Self::simulated_model([2, 85], 5)
    }

    pub(crate) fn simulated_f1() -> Self {
        let mut bus = Sim::for_model(Model::try_from([1, 63]).unwrap());
        bus.firmware[2] = 1;
        for (addr, v) in [
            (6, 25),
            (8, 3),
            (6960, 1),
            (6962, 3),
            (6984, 1),
            (6986, 28),
            (6988, 2),
            (6990, 4),
        ] {
            bus.memory[addr..addr + 2].copy_from_slice(&pair(v));
        }
        let turn = [208, 7, 200, 0];
        bus.memory[195..199].copy_from_slice(&turn);
        bus.memory[199] = checksum(&turn);
        for (i, (speed, gain)) in [(0, 80), (30, 99), (70, 140), (140, 153), (220, 245)]
            .into_iter()
            .enumerate()
        {
            let addr = 6964 + 4 * i;
            bus.memory[addr..addr + 4].copy_from_slice(&record([gain, 0, speed]));
        }
        Self::read(&mut bus, &Device::mock()).unwrap()
    }

    pub(crate) fn simulated_model(id: [u8; 2], link: u8) -> Self {
        let model = Model::try_from(id).unwrap();
        let mut bus = Sim::for_model(model);
        bus.link = link;
        let mut device = Device::mock();
        if matches!(link, 2 | 3 | 6 | 7) {
            device.wireless = false;
            device.usb = model.usb;
        }
        Self::read(&mut bus, &device).unwrap()
    }
}

impl Bus for Sim {
    fn exchange(&mut self, mut p: Frame) -> Result<Option<Frame>> {
        assert_eq!(p[0], 8);
        assert_eq!(p.iter().copied().fold(0u8, u8::wrapping_add), 0x55);
        let address = u16::from_be_bytes([p[3], p[4]]);
        let addr = usize::from(address);
        let size = p[5] as usize;
        assert!(size <= 10);
        self.requests.push(p);
        let data: &[u8] = match p[1] {
            ONLINE => &[self.online as u8],
            MODEL => &self.model,
            INFO => {
                assert_eq!(size, 8);
                &[0, 0, 0, 0, self.model[0], self.model[1], self.link, 0]
            }
            PROFILE => &[self.profile],
            BATTERY => &self.battery,
            FIRMWARE => &self.firmware,
            RECEIVER_VERSION => &[2, 0],
            0x17 => &self.range,
            0x16 => {
                assert_eq!((addr, size), (0, 10));
                assert_eq!(&p[7..16], &[0; 9]);
                if !self.ignore_writes {
                    self.range.copy_from_slice(&p[6..16]);
                }
                &[]
            }
            SET_PROFILE => {
                assert_eq!((addr, size), (0, 1));
                assert!(p[6] < PROFILE_COUNT);
                if !self.ignore_writes {
                    self.profile = p[6];
                    self.memory[4..6].copy_from_slice(&pair(1));
                }
                &[]
            }
            READ => {
                if self.switch_during_read && addr == 189 {
                    self.profile = 3;
                }
                &self.memory[addr..addr + size]
            }
            WRITE => {
                self.writes.push(address);
                if !self.ignore_writes {
                    self.memory[addr..addr + size].copy_from_slice(&p[6..6 + size]);
                }
                return Ok(None);
            }
            _ => panic!("{}", tr("Commande inattendue")),
        };
        p[5] = data.len() as u8;
        p[6..6 + data.len()].copy_from_slice(data);
        p[16] = checksum(&p[..16]);
        Ok(Some(p))
    }
}

#[test]
fn catalogue_round_trips_wired_and_wireless_settings() {
    for &model in models::MODELS {
        for wireless in [true, false] {
            let mut bus = Sim::for_model(model);
            let mut device = Device::mock();
            if !wireless {
                device.usb = model.usb;
                device.wireless = false;
                bus.link = 3;
            }
            let m = Mouse::read(&mut bus, &device).unwrap();
            assert_eq!(m.settings.model, model);
            assert_eq!(
                m.settings.stages,
                [Dpi { x: 400, y: 400 }, Dpi { x: 1300, y: 1300 }]
            );
            assert_eq!(m.battery.is_some(), model.reports_battery(wireless));
            assert_eq!(
                m.can_cycle_profile(),
                matches!(model.id, [1, _] | [2, 85 | 100 | 110 | 114 | 115 | 124..=129 | 131 | 133..=135])
            );
            assert!(bus.mutations().is_empty());
            let mut next = m.settings.clone();
            let x = model.sensor.max_dpi();
            let y = if model.xy() {
                model.sensor.min_dpi()
            } else {
                x
            };
            next.stages[0] = Dpi { x, y };
            next.lift = model.sensor.lift_count();
            next.rate = 4000;
            next.buttons[3] = [2, 1, 0];
            let imported = serde_json::from_slice(&serde_json::to_vec(&next).unwrap()).unwrap();
            let preset = m.prepare_preset(imported).unwrap();
            assert_eq!(m.update(&mut bus, &preset).unwrap().settings, next);
            assert!(!bus.writes.contains(&116));
            assert_eq!(
                bus.writes.contains(&6912),
                model.sensor == Sensor::Paw3955Master
            );
            assert_eq!(
                bus.writes.contains(&12),
                model.sensor != Sensor::Paw3955Master
            );
            assert_eq!(bus.writes.contains(&10), next.lift != 0);
        }
    }
}

#[test]
fn rejects_cross_model_presets_and_keeps_legacy_a9_profiles() {
    let a9 = Mouse::simulated();
    let mut json = serde_json::to_value(&a9.settings).unwrap();
    json.as_object_mut().unwrap().remove("model");
    let restored: Settings = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(restored, a9.settings);
    json["model"] = serde_json::json!([255, 255]);
    assert!(serde_json::from_value::<Settings>(json).is_err());
    let f1 = Mouse::simulated_model([2, 36], 5);
    let x1 = Mouse::simulated_model([2, 38], 5);
    assert!(x1.prepare_preset(f1.settings.clone()).is_err());
    let mut bus = Sim::for_model(x1.settings.model);
    assert!(f1.read_live(&mut bus).unwrap().is_none());
    assert!(f1.update(&mut bus, &f1.settings).is_err());
    assert!(bus.mutations().is_empty());
    let mut wired = Device::mock();
    wired.wireless = false;
    wired.usb = f1.settings.model.usb;
    bus.link = 3;
    assert!(Mouse::read(&mut bus, &wired).is_err());
}

#[test]
fn capabilities_block_unsupported_edits_before_any_write() {
    for (id, change) in [
        ([2, 88], "lift"),
        ([2, 128], "xy"),
        ([2, 99], "xy"),
        ([2, 42], "button"),
        ([1, 6], "zero"),
        ([1, 60], "max"),
        ([2, 38], "profile"),
    ] {
        let m = Mouse::simulated_model(id, 5);
        let mut bus = Sim::for_model(m.settings.model);
        let mut next = m.settings.clone();
        next.straight = true;
        match change {
            "lift" => next.lift = 1,
            "xy" => next.stages[0].x = 800,
            "button" => next.buttons[5] = [2, 1, 0],
            "zero" => next.debounce = 0,
            "max" => next.stages[0].y = 50_001,
            "profile" => next.buttons[2] = [9, 161, 0],
            _ => unreachable!(),
        }
        assert!(m.update(&mut bus, &next).is_err(), "{change}");
        assert!(bus.mutations().is_empty());
    }
}

#[test]
fn polling_limits_follow_current_link_not_the_saved_rate() {
    for (code, limit) in [1000, 4000, 1000, 8000, 2000, 8000, 2000, 4000]
        .into_iter()
        .enumerate()
    {
        let mouse = Mouse::simulated_model([2, 40], code as u8);
        assert_eq!(mouse.max_rate, limit);
    }
    let mouse = Mouse::simulated_model([2, 40], 0);
    let mut bus = Sim::for_model(mouse.settings.model);
    bus.link = 0;
    let mut next = mouse.settings.clone();
    next.straight = true;
    next.rate = 8000;
    assert!(mouse.prepare_preset(next.clone()).is_err());
    assert!(mouse.update(&mut bus, &next).is_err());
    assert!(bus.mutations().is_empty());
    next.rate = 1000;
    assert_eq!(mouse.update(&mut bus, &next).unwrap().settings, next);
    bus.link = 8;
    assert!(Mouse::read(&mut bus, &Device::mock()).is_err());
}

#[test]
fn filters_sensor_options_by_model_and_firmware_revision() {
    for (id, firmware, performance, angle, long_range) in [
        ([2, 85], [1, 0x77, 0], true, true, true),
        ([2, 85], [1, 0x76, 0], false, false, false),
        ([2, 83], [1, 0x29, 0], false, false, false),
        ([2, 83], [1, 0x30, 0], false, true, false),
        ([2, 38], [2, 0x99, 0], false, false, false),
        ([2, 38], [3, 0, 0], true, true, true),
        ([2, 38], [0xfe, 0xab, 0], false, false, false),
        ([2, 128], [1, 0, 0], true, false, true),
        ([2, 88], [3, 0, 0], true, true, false),
        ([1, 63], [1, 0, 0], true, true, true),
    ] {
        let mut bus = Sim::for_model(Model::try_from(id).unwrap());
        bus.firmware = firmware;
        let mouse = Mouse::read(&mut bus, &Device::mock()).unwrap();
        let a = mouse.settings.advanced;
        assert_eq!(a.sensor_mode.is_some(), performance);
        assert_eq!(a.angle.is_some(), angle);
        assert_eq!(a.long_range.is_some(), long_range);
        assert_eq!(bus.requests.iter().any(|r| r[1] == 0x17), long_range);
        assert!(bus.mutations().is_empty());
    }
}

#[test]
fn legacy_presets_keep_all_new_device_blocks() {
    let mouse = Mouse::simulated_f1();
    let mut profile = serde_json::to_value(&mouse.settings).unwrap();
    profile["advanced"] = serde_json::to_value(Advanced::default()).unwrap();
    for field in ["tuning", "lighting", "tracking", "turn"] {
        profile.as_object_mut().unwrap().remove(field);
    }
    let old = serde_json::from_value(profile).unwrap();
    assert_eq!(mouse.prepare_preset(old).unwrap(), mouse.settings);
}

#[test]
fn old_firmware_preserves_unreadable_turn_but_refuses_a_new_assignment() {
    let mut bus = Sim::new();
    bus.memory[108..112].copy_from_slice(&record([12, 0, 0]));
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.motion_sync = false;
    next.buttons[3] = [1, 8, 0];
    next.buttons[4] = [12, 0, 0];
    assert!(m.update(&mut bus, &next).is_err());
    assert!(bus.mutations().is_empty());
    next.buttons = m.settings.buttons;
    m.update(&mut bus, &next).unwrap();
    assert_eq!(bus.writes, [171]);
}

#[test]
fn firmware_feature_bits_control_turn_and_scan_rate() {
    let mut bus = Sim::new();
    bus.firmware[2] = 1;
    let data = [100, 0, 100, 0];
    bus.memory[195..199].copy_from_slice(&data);
    bus.memory[199] = checksum(&data);
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.buttons[3] = [12, 0, 0];
    next.turn = Some(Turn {
        left: true,
        count: 1200,
        duration: 150,
    });
    next.advanced.sensor_mode = Some(3);
    let mut invalid = next.clone();
    invalid.buttons[4] = [12, 0, 0];
    assert!(m.update(&mut bus, &invalid).is_err());
    assert!(bus.mutations().is_empty());
    assert_eq!(m.update(&mut bus, &next).unwrap().settings, next);
    assert_eq!(&bus.memory[195..199], &[176, 132, 150, 0]);
    assert_eq!(bus.writes, [195, 108, 181]);
}

#[test]
fn captured_packets() {
    assert_eq!(
        frame(BATTERY, 0, 0, &[]),
        [8, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x49]
    );
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    assert_eq!(m.firmware, "2.01");
    assert_eq!(m.receiver_firmware.as_deref(), Some("2.00"));
    assert_eq!(m.settings.rate, 2000);
    assert_eq!(
        m.settings.stages,
        [Dpi { x: 400, y: 400 }, Dpi { x: 1300, y: 1300 }]
    );
    assert_eq!(m.settings.sleep, 60);
    assert_eq!(m.settings.buttons[5], [2, 1, 0]);
    assert_eq!(
        m.settings.advanced,
        Advanced {
            angle: Some(0),
            angle_enabled: Some(false),
            sensor_mode: Some(0),
            sensor_sleep: Some(60),
            sensor_sleep_enabled: Some(false),
            long_range: Some(false),
            fps13k: false,
        }
    );
    m.update(&mut bus, &m.settings).unwrap();
    assert!(bus.mutations().is_empty());
}

#[test]
fn dpi_round_trip_including_high_bits() {
    let sensor = Sensor::Paw3395Ultra;
    let mut bus = Sim::new();
    for x in (100..=30_000).step_by(50) {
        let d = Dpi { x, y: 30_100 - x };
        d.write(&mut bus, sensor, 0).unwrap();
        assert_eq!(checksum(&bus.memory[12..16]), 0);
        assert_eq!(Dpi::read(&mut bus, sensor, 0).unwrap(), d);
    }
    Dpi { x: 400, y: 400 }.write(&mut bus, sensor, 0).unwrap();
    assert_eq!(bus.memory[12..16], [7, 7, 0, 71]);
}

#[test]
fn changes_only_requested_fields_and_checks_them() {
    let mut bus = Sim::new();
    let old = bus.memory;
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.stages.push(Dpi { x: 800, y: 30_000 });
    next.active = 2;
    next.buttons[3] = [2, 2, 0];
    next.rate = 8000;
    next.motion_sync = false;
    next.lift = 2;
    let result = m.update(&mut bus, &next).unwrap();
    assert_eq!(result.settings, next);
    assert_eq!(bus.writes, [108, 20, 10, 171, 2, 0]);
    assert_eq!(bus.memory[6..10], old[6..10]);
    assert_eq!(bus.memory[24..108], old[24..108]);
    assert_eq!(bus.memory[173..], old[173..]);
}

#[test]
fn rejects_stale_or_invalid_edits_before_writing() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.stages[0].x = 651;
    assert!(m.update(&mut bus, &next).is_err());
    next.stages[0].x = 650;
    next.buttons[0] = [0; 3];
    assert!(m.update(&mut bus, &next).is_err());
    next.buttons[0] = [1, 1, 0];
    bus.memory[4..6].copy_from_slice(&[1, 84]);
    assert!(m.update(&mut bus, &next).is_err());
    bus.memory[4] = 9;
    assert!(Mouse::read(&mut bus, &Device::mock()).is_err());
    assert!(bus.writes.is_empty());
}

#[test]
fn wrong_mouse_or_sleeping_receiver_never_written() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.sleep = 120;
    bus.online = false;
    assert!(m.update(&mut bus, &next).is_err());
    bus.online = true;
    bus.model = [2, 87];
    assert!(m.update(&mut bus, &next).is_err());
    assert!(bus.writes.is_empty());
}

#[test]
fn failed_readback_stops_batch() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.debounce = 5;
    next.straight = true;
    bus.ignore_writes = true;
    assert!(m.update(&mut bus, &next).is_err());
    assert_eq!(bus.writes, [169]);
}

#[test]
fn addresses_are_big_endian_and_payloads_bounded() {
    let mut bus = Sim::new();
    assert_eq!(bus.read::<4>(READ, 0x1b4c).unwrap(), [0xff; 4]);
    assert_eq!(
        bus.requests[0],
        [8, 8, 0, 0x1b, 0x4c, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xda]
    );
    bus.write_checked(0x0120, [1, 2, 3]).unwrap();
    assert_eq!(&bus.memory[288..291], &[1, 2, 3]);
    assert_eq!(&bus.requests[1][3..6], &[1, 32, 3]);
    assert_eq!(&bus.requests[2][3..6], &[1, 32, 3]);
    assert!(bus.write_checked(0, [0; 11]).is_err());
    assert!(bus.read::<0>(READ, 0).is_err());
    assert_eq!(bus.requests.len(), 3);
}

#[test]
fn live_only_reads_status_and_header() {
    for wireless in [true, false] {
        let mut bus = Sim::new();
        let mut device = Device::mock();
        if !wireless {
            device.wireless = false;
            device.usb = 0x373b_1117;
            bus.link = 3;
        }
        let m = Mouse::read(&mut bus, &device).unwrap();
        bus.requests.clear();
        bus.battery = [73, 0];
        let current = m.read_live(&mut bus).unwrap().unwrap();
        assert_eq!((current.battery, current.charging), (Some(73), false));
        assert_eq!(current.settings, m.settings);
        assert_eq!(current.firmware, m.firmware);
        assert_eq!(current.profile, m.profile);
        let expected = [ONLINE, MODEL, BATTERY, PROFILE, READ];
        let commands: Vec<_> = bus.requests.iter().map(|p| p[1]).collect();
        assert_eq!(commands, &expected[usize::from(!wireless)..]);
        assert_eq!(bus.requests.last().unwrap(), &frame(READ, 0, 6, &[]));
    }
}

#[test]
fn live_invalidates_on_any_header_or_profile_change_and_rejects_bad_reads() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    for (address, value) in [(0, 1), (2, 3), (4, 1)] {
        let mut changed = Sim::new();
        changed.memory[address..address + 2].copy_from_slice(&pair(value));
        assert!(m.read_live(&mut changed).unwrap().is_none());
        assert!(changed.mutations().is_empty());
    }
    bus.profile = 3;
    assert!(m.read_live(&mut bus).unwrap().is_none());
    bus.profile = 0;
    bus.memory[1] ^= 1;
    assert!(m.read_live(&mut bus).is_err());
    bus.memory[1] ^= 1;
    bus.model = [2, 86];
    assert!(m.read_live(&mut bus).is_err());
    bus.model = [2, 85];
    bus.online = false;
    assert!(m.read_live(&mut bus).is_err());
    assert!(bus.mutations().is_empty());
}

#[test]
fn performance_rotation_and_range_use_exact_hub_blocks() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.advanced.sensor_mode = Some(2);
    next.advanced.sensor_sleep_enabled = Some(true);
    next.advanced.sensor_sleep = Some(1800);
    next.advanced.angle = Some(-30);
    next.advanced.angle_enabled = Some(true);
    next.advanced.long_range = Some(true);
    let applied = m.update(&mut bus, &next).unwrap();
    assert_eq!(applied.settings, next);
    assert_eq!(
        bus.mutations(),
        [
            frame(WRITE, 181, 6, &[1, 84, 180, 161, 2, 83]),
            frame(WRITE, 189, 4, &[226, 115, 1, 84]),
            frame(0x16, 0, 10, &[1]),
        ]
    );
    assert_eq!(&bus.memory[173..175], &[6, 79]);
    assert_eq!(&bus.memory[187..189], &[255; 2]);
    assert_eq!(&bus.memory[6..10], &[0, 85, 0, 85]);
    assert_eq!(&bus.memory[227..229], &[255; 2]);
    assert_eq!(&bus.memory[6988..6992], &[255; 4]);

    bus.requests.clear();
    next.advanced.angle = Some(30);
    applied.update(&mut bus, &next).unwrap();
    assert_eq!(bus.mutations(), [frame(WRITE, 189, 4, &[30, 55, 1, 84])]);
}

#[test]
fn mode_preserves_sleep_and_sleep_does_not_force_the_sensor_on() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.advanced.sensor_mode = Some(1);
    let m = m.update(&mut bus, &next).unwrap();
    assert_eq!(
        bus.mutations(),
        [frame(WRITE, 181, 6, &[0, 85, 6, 79, 1, 84])]
    );
    next.sleep = 120;
    m.update(&mut bus, &next).unwrap();
    assert_eq!(bus.writes, [181, 173]);
}

#[test]
fn bad_optional_blocks_are_unavailable_not_repaired() {
    for (addr, value) in [
        (181, 2),
        (183, 0),
        (185, 3),
        (189, 31),
        (189, 225),
        (191, 2),
    ] {
        let mut bus = Sim::new();
        bus.memory[addr..addr + 2].copy_from_slice(&pair(value));
        let a = Mouse::read(&mut bus, &Device::mock())
            .unwrap()
            .settings
            .advanced;
        assert_eq!(a.sensor_mode.is_none(), addr < 189);
        assert_eq!(a.sensor_sleep.is_none(), addr < 189);
        assert_eq!(a.sensor_sleep_enabled.is_none(), addr < 189);
        assert_eq!(a.angle.is_none(), addr >= 189);
        assert_eq!(a.angle_enabled.is_none(), addr >= 189);
    }
    let mut bus = Sim::new();
    bus.memory[182] ^= 1;
    bus.memory[192] ^= 1;
    bus.range[1] = 1;
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    assert_eq!(m.settings.advanced, Advanced::default());
    let mut next = m.settings.clone();
    next.stages[0].x = 800;
    next.advanced.angle = Some(0);
    next.advanced.angle_enabled = Some(true);
    assert!(m.update(&mut bus, &next).is_err());
    assert!(bus.mutations().is_empty());
    next.advanced = Advanced::default();
    m.update(&mut bus, &next).unwrap();
    assert_eq!(bus.writes, [12]);
}

#[test]
fn unsupported_firmware_cannot_enable_advanced_features_or_profiles() {
    let mut bus = Sim::new();
    bus.firmware = [1, 0x76, 0];
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    assert_eq!(m.settings.advanced, Advanced::default());
    assert!(bus.requests.iter().all(|p| p[1] != 0x17));
    let mut next = m.settings.clone();
    next.advanced.long_range = Some(true);
    assert!(m.update(&mut bus, &next).is_err());
    assert!(m.select(&mut bus, 1).is_err());
    assert!(bus.mutations().is_empty());
}

#[test]
fn settings_import_checks_ranges_unknown_fields_and_capabilities_before_writes() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let saved = serde_json::to_value(&m.settings).unwrap();
    let restored: Settings = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(restored, m.settings);
    restored.validate().unwrap();
    for path in ["", "/advanced", "/stages/0"] {
        let mut unknown = saved.clone();
        unknown.pointer_mut(path).unwrap()["unsupported"] = true.into();
        assert!(serde_json::from_value::<Settings>(unknown).is_err());
    }
    for field in ["wheel_debounce", "fast_trigger", "dpi_toggle"] {
        let mut data = saved.clone();
        data["advanced"][field] = true.into();
        assert!(serde_json::from_value::<Settings>(data).is_err());
    }
    for (field, value) in [
        ("angle", serde_json::json!(-31)),
        ("angle", serde_json::json!(31)),
        ("angle_enabled", serde_json::Value::Null),
        ("sensor_mode", serde_json::json!(3)),
        ("sensor_sleep", serde_json::json!(61)),
        ("sensor_sleep", serde_json::json!(0)),
        ("sensor_sleep_enabled", serde_json::Value::Null),
    ] {
        let mut data = saved.clone();
        data["advanced"][field] = value;
        let mut next: Settings = serde_json::from_value(data).unwrap();
        next.stages[0].x = 800;
        assert!(next.validate().is_err(), "{field}");
        assert!(m.update(&mut bus, &next).is_err(), "{field}");
    }
    let mut next = m.settings.clone();
    next.advanced.long_range = None;
    assert!(m.update(&mut bus, &next).is_err());
    next = m.settings.clone();
    next.buttons[1] = [255; 3];
    assert!(next.validate().is_err());
    assert!(m.update(&mut bus, &next).is_err());
    assert!(bus.mutations().is_empty());
}

#[test]
fn bindings_are_loaded_validated_and_reread_with_the_profile() {
    use actions::{Key, Macro, SHORTCUT, Shortcut, Slot, Step};
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.buttons[3] = SHORTCUT;
    next.bindings.shortcuts[3] = Slot::Known(Shortcut::Keyboard {
        modifiers: vec![224],
        key: 6,
    });
    next.buttons[4] = [6, 11, 1];
    next.bindings.macros[11] = Slot::Known(Macro {
        steps: vec![Step {
            key: Key::WheelUp,
            down: true,
            delay_ms: 300,
        }],
    });
    let saved = serde_json::to_string(&next).unwrap();
    let restored: Settings = serde_json::from_str(&saved).unwrap();
    restored.validate().unwrap();
    let m = m.update(&mut bus, &restored).unwrap();
    assert_eq!(m.settings, next);
    assert!(bus.writes.contains(&(256 + 3 * 32)));
    assert!(bus.writes.contains(&(768 + 11 * 384)));
    next.buttons[3] = [1, 8, 0];
    let m = m.update(&mut bus, &next).unwrap();
    m.settings.validate().unwrap();
    assert_eq!(m.settings.bindings, restored.bindings);
    next.bindings.shortcuts[3] = Slot::Known(Shortcut::Media(0xffff));
    assert!(next.validate().is_err());
}

#[test]
fn older_preset_preserves_unused_shortcuts_and_macros() {
    use actions::{Key, Macro, SHORTCUT, Shortcut, Slot, Step};
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.buttons[3] = SHORTCUT;
    next.bindings.shortcuts[3] = Slot::Known(Shortcut::Media(0xcd));
    next.bindings.macros[1] = Slot::Known(Macro {
        steps: vec![Step {
            key: Key::WheelDown,
            down: true,
            delay_ms: 20,
        }],
    });
    let updated = m.update(&mut bus, &next).unwrap();
    let preset = updated.prepare_preset(m.settings.clone()).unwrap();
    assert_eq!(preset.buttons, m.settings.buttons);
    assert_eq!(preset.bindings, next.bindings);
    bus.writes.clear();
    updated.update(&mut bus, &preset).unwrap();
    assert_eq!(bus.writes, [108]);
    let mut invalid = m.settings;
    invalid.buttons[4] = [6, 1, 1];
    assert!(updated.prepare_preset(invalid).is_err());
}

#[test]
fn protected_or_invalid_bindings_block_even_unrelated_writes() {
    use actions::{Key, Macro, Slot, Step};
    let mut bus = Sim::new();
    bus.memory[768] = 9;
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.stages[0].x = 800;
    next.advanced.long_range = Some(true);
    next.buttons[4] = [6, 0, 1];
    next.bindings.macros[0] = Slot::Unknown(vec![9]);
    assert!(next.validate().is_err());
    assert!(m.update(&mut bus, &next).is_err());
    next.bindings.macros[0] = Slot::Known(Macro {
        steps: vec![Step {
            key: Key::WheelDown,
            down: true,
            delay_ms: 300,
        }],
    });
    assert!(m.update(&mut bus, &next).is_err());
    assert!(bus.mutations().is_empty());
}

#[test]
fn range_failure_stops_before_later_writes() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    let mut next = m.settings.clone();
    next.advanced.long_range = Some(true);
    next.rate = 1000;
    bus.ignore_writes = true;
    assert!(m.update(&mut bus, &next).is_err());
    assert_eq!(bus.mutations(), [frame(0x16, 0, 10, &[1])]);
    assert_eq!(bus.requests.last().unwrap()[1], 0x17);
}

#[test]
fn profile_selection_guards_current_state_and_never_replays_settings() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    assert_eq!(PROFILE_COUNT, 4);
    bus.battery = [60, 0];
    assert_eq!(m.select(&mut bus, 0).unwrap().battery, Some(60));
    assert!(bus.mutations().is_empty());
    let next = m.select(&mut bus, 3).unwrap();
    assert_eq!(next.profile, 3);
    assert_eq!(next.settings.active, 1);
    assert_eq!(bus.mutations(), [frame(0x0f, 0, 1, &[3])]);
    assert!(m.select(&mut bus, 1).is_err());
    assert_eq!(bus.mutations().len(), 1);
}

#[test]
fn ignored_profile_selection_is_not_retried() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    bus.ignore_writes = true;
    assert!(m.select(&mut bus, 1).is_err());
    assert_eq!(bus.mutations(), [frame(0x0f, 0, 1, &[1])]);
}

#[test]
fn rejects_invalid_profiles_stale_advanced_state_and_torn_reads() {
    let mut bus = Sim::new();
    let m = Mouse::read(&mut bus, &Device::mock()).unwrap();
    assert!(m.select(&mut bus, 4).is_err());
    assert!(m.select(&mut bus, u8::MAX).is_err());
    bus.range[0] = 1;
    assert!(m.select(&mut bus, 1).is_err());
    assert!(m.update(&mut bus, &m.settings).is_err());
    bus.range[0] = 0;
    bus.switch_during_read = true;
    assert!(m.select(&mut bus, 2).is_err());
    bus.profile = 4;
    assert!(Mouse::read(&mut bus, &Device::mock()).is_err());
    assert!(bus.mutations().is_empty());
}
