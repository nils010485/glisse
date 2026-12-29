use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::{ACTIONS, Action, Bus, READ, checksum, record};
use crate::i18n::tr;

pub const SHORTCUT: Action = [5, 0, 0];
pub const MACRO_SLOTS: usize = 12;
pub const MAX_EVENTS: usize = 70;
pub const MAX_LOOPS: u8 = 249;

pub const EXTRA_ACTIONS: &[(Action, &str)] = &[
    ([9, 161, 0], "Profil 1"),
    ([9, 162, 0], "Profil 2"),
    ([9, 163, 0], "Profil 3"),
    ([9, 164, 0], "Profil 4"),
    ([9, 255, 0], "Cycle des profils"),
    ([1, 0, 0], "Bouton neutralisé"),
    ([4, 50, 2], "Double clic (50 ms)"),
    ([4, 50, 3], "Triple clic (50 ms)"),
    ([4, 50, 0], "Rafale en maintenant (50 ms)"),
];

pub const MACRO_MODES: &[(u8, &str)] = &[
    (1, "Une fois"),
    (254, "Pendant le maintien"),
    (253, "Jusqu’au prochain appui sur ce bouton"),
    (255, "Jusqu’au prochain appui sur un bouton"),
];

pub const MEDIA: &[(u16, &str)] = &[
    (0x006f, "Augmenter la luminosité"),
    (0x0070, "Réduire la luminosité"),
    (0x0183, "Lecteur multimédia"),
    (0x00b7, "Arrêter la lecture"),
    (0x00cd, "Lecture / pause"),
    (0x00b6, "Piste précédente"),
    (0x00b5, "Piste suivante"),
    (0x00e2, "Couper / rétablir le son"),
    (0x00e9, "Augmenter le volume"),
    (0x00ea, "Réduire le volume"),
    (0x018a, "Messagerie"),
    (0x0223, "Accueil du navigateur"),
    (0x0221, "Rechercher"),
    (0x0227, "Actualiser"),
    (0x022a, "Favoris"),
    (0x0226, "Arrêter le chargement"),
    (0x0225, "Page suivante"),
    (0x0224, "Page précédente"),
    (0x0192, "Calculatrice"),
    (0x0194, "Explorateur de fichiers"),
];

pub const MODIFIERS: &[(u8, &str)] = &[(224, "Ctrl"), (225, "Maj"), (226, "Alt"), (227, "Super")];

#[rustfmt::skip]
pub const KEYS: &[(u8, &str)] = &[
    (4, "A"), (5, "B"), (6, "C"), (7, "D"), (8, "E"), (9, "F"), (10, "G"),
    (11, "H"), (12, "I"), (13, "J"), (14, "K"), (15, "L"), (16, "M"), (17, "N"),
    (18, "O"), (19, "P"), (20, "Q"), (21, "R"), (22, "S"), (23, "T"), (24, "U"),
    (25, "V"), (26, "W"), (27, "X"), (28, "Y"), (29, "Z"),
    (30, "1"), (31, "2"), (32, "3"), (33, "4"), (34, "5"), (35, "6"),
    (36, "7"), (37, "8"), (38, "9"), (39, "0"),
    (40, "Entrée"), (41, "Échap"), (42, "Retour arrière"), (43, "Tab"), (44, "Espace"),
    (45, "-"), (46, "="), (47, "["), (48, "]"), (49, "\\"), (51, ";"), (52, "'"),
    (53, "`"), (54, ","), (55, "."), (56, "/"), (57, "Verr. maj"),
    (58, "F1"), (59, "F2"), (60, "F3"), (61, "F4"), (62, "F5"), (63, "F6"),
    (64, "F7"), (65, "F8"), (66, "F9"), (67, "F10"), (68, "F11"), (69, "F12"),
    (70, "Impr. écran"), (71, "Arrêt défil."), (72, "Pause"), (73, "Insertion"),
    (74, "Début"), (75, "Page haut"), (76, "Suppr."), (77, "Fin"), (78, "Page bas"),
    (79, "→"), (80, "←"), (81, "↓"), (82, "↑"), (83, "Verr. num"),
    (84, "Pavé /"), (85, "Pavé *"), (86, "Pavé -"), (87, "Pavé +"), (88, "Pavé Entrée"),
    (89, "Pavé 1"), (90, "Pavé 2"), (91, "Pavé 3"), (92, "Pavé 4"), (93, "Pavé 5"),
    (94, "Pavé 6"), (95, "Pavé 7"), (96, "Pavé 8"), (97, "Pavé 9"), (98, "Pavé 0"),
    (99, "Pavé ."), (101, "Menu"),
    (224, "Ctrl gauche"), (225, "Maj gauche"), (226, "Alt gauche"), (227, "Super gauche"),
    (228, "Ctrl droit"), (229, "Maj droite"), (230, "Alt droit"), (231, "Super droit"),
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bindings {
    pub shortcuts: [Slot<Shortcut>; 6],
    pub macros: [Slot<Macro>; MACRO_SLOTS],
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot<T> {
    #[default]
    Empty,
    Known(T),
    Unknown(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Shortcut {
    Keyboard { modifiers: Vec<u8>, key: u8 },
    Media(u16),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Macro {
    pub steps: Vec<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub key: Key,
    pub down: bool,
    pub delay_ms: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Key {
    Keyboard(u8),
    Mouse(u8),
    Media(u8),
    WheelUp,
    WheelDown,
}

fn lookup<T: PartialEq>(list: &[(T, &'static str)], value: T) -> Option<&'static str> {
    list.iter().find(|(code, _)| *code == value).map(|p| p.1)
}

fn simple_label(action: Action) -> Option<&'static str> {
    lookup(ACTIONS, action).or_else(|| lookup(EXTRA_ACTIONS, action))
}

impl Bindings {
    pub fn label(&self, index: usize, action: Action) -> String {
        if let Some(name) = simple_label(action) {
            return tr(name).into();
        }
        match action {
            SHORTCUT => match self.shortcuts.get(index) {
                Some(Slot::Known(Shortcut::Keyboard { modifiers, key })) => modifiers
                    .iter()
                    .map(|&code| lookup(MODIFIERS, code).unwrap_or("?"))
                    .chain([lookup(KEYS, *key).unwrap_or("?")])
                    .map(tr)
                    .collect::<Vec<_>>()
                    .join(" + "),
                Some(Slot::Known(Shortcut::Media(code))) => {
                    tr(lookup(MEDIA, *code).unwrap_or("Multimédia inconnu")).into()
                }
                _ => tr("Raccourci inconnu").into(),
            },
            [6, slot, mode] if usize::from(slot) < MACRO_SLOTS => {
                let name = match mode {
                    2..=MAX_LOOPS => crate::tf!("{} fois", mode),
                    _ => tr(lookup(MACRO_MODES, mode).unwrap_or("Mode inconnu")).into(),
                };
                format!("M{} · {name}", slot + 1)
            }
            [4, ms @ 3..=255, n @ 0..=3] => {
                if n == 0 {
                    crate::tf!("Rafale en maintenant ({} ms)", ms)
                } else {
                    crate::tf!("Rafale × {} ({} ms)", n, ms)
                }
            }
            [a, b, c] => format!("{} {a:02X} {b:02X} {c:02X}", tr("Action")),
        }
    }
}

fn keyboard_code(code: u8) -> Result<[u8; 2]> {
    ensure!(
        lookup(KEYS, code).is_some(),
        crate::tf!("Touche HID inconnue : {}", code)
    );
    Ok(if code >= 224 {
        [0, 1 << (code - 224)]
    } else {
        [1, code]
    })
}

fn keyboard_usage(kind: u8, value: u8) -> Result<u8> {
    match kind {
        0 if value.is_power_of_two() => Ok(224 + value.trailing_zeros() as u8),
        1 => Ok(value),
        _ => anyhow::bail!(tr("Code clavier non reconnu")),
    }
}

fn events<const WIDTH: usize>(data: &[u8], max: usize) -> Result<&[[u8; WIDTH]]> {
    let count = usize::from(*data.first().context(tr("Compteur manquant"))?);
    ensure!(
        (1..=max).contains(&count),
        tr("Nombre d’événements invalide")
    );
    let end = 1 + WIDTH * count;
    ensure!(
        data.len() > end && checksum(&data[..=end]) == 0,
        tr("Séquence tronquée ou corrompue")
    );
    Ok(data[1..end].as_chunks::<WIDTH>().0)
}

impl Shortcut {
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut keys = Vec::new();
        match self {
            Self::Keyboard { modifiers, key } => {
                ensure!(
                    modifiers.len() <= 2 && (modifiers.is_empty() || *key < 224),
                    tr("Accord clavier invalide")
                );
                for &code in modifiers {
                    let [kind, value] = keyboard_code(code)?;
                    ensure!(
                        lookup(MODIFIERS, code).is_some() && !keys.contains(&[kind, value, 0]),
                        tr("Modificateur invalide ou répété")
                    );
                    keys.push([kind, value, 0]);
                }
                let [kind, value] = keyboard_code(*key)?;
                keys.push([kind, value, 0]);
            }
            Self::Media(code) => {
                ensure!(
                    lookup(MEDIA, *code).is_some(),
                    tr("Commande multimédia inconnue")
                );
                let [lo, hi] = code.to_le_bytes();
                keys.push([2, lo, hi]);
            }
        }
        let mut data = vec![2 * keys.len() as u8];
        for state in [0x80, 0x40] {
            for &[kind, lo, hi] in &keys {
                data.extend([state | kind, lo, hi]);
            }
        }
        data.push(checksum(&data));
        Ok(data)
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        let raw = events::<3>(data, 6)?;
        let shortcut = if let [0x82, lo, hi] = raw[0] {
            Self::Media(u16::from_le_bytes([lo, hi]))
        } else {
            let mut modifiers = raw[..raw.len() / 2]
                .iter()
                .map(|e| keyboard_usage(e[0] & 7, e[1]))
                .collect::<Result<Vec<_>>>()?;
            let key = modifiers.pop().context(tr("Touche absente"))?;
            Self::Keyboard { modifiers, key }
        };
        ensure!(
            data.starts_with(&shortcut.encode()?),
            tr("Raccourci non reconnu")
        );
        Ok(shortcut)
    }
}

const MACRO_HEADER: [u8; 31] = {
    let mut bytes = [0xff; 31];
    bytes[0] = 8;
    let mut i = 1;
    while i <= 8 {
        bytes[i] = 2;
        i += 1;
    }
    bytes
};

impl Macro {
    pub fn encode(&self) -> Result<Vec<u8>> {
        ensure!(
            (1..=MAX_EVENTS).contains(&self.steps.len()),
            tr("Longueur de macro invalide")
        );
        let mut data = MACRO_HEADER.to_vec();
        data.push(0);
        let mut pressed = Vec::new();
        for &Step {
            key,
            down,
            delay_ms,
        } in &self.steps
        {
            ensure!(delay_ms != 0, tr("Délai de macro nul"));
            let [hi, lo] = delay_ms.to_be_bytes();
            let [kind, value] = match key {
                Key::Keyboard(code) => keyboard_code(code)?,
                Key::Mouse(code @ (1 | 2 | 4 | 8 | 16)) => [4, code],
                Key::Media(code) if lookup(MEDIA, u16::from(code)).is_some() => [2, code],
                Key::WheelUp | Key::WheelDown => {
                    ensure!(down, tr("La molette ne se relâche pas"));
                    let direction = if key == Key::WheelUp { 1 } else { 255 };
                    data.extend([6, direction, 0, hi, lo, 6, 0, 0, hi, lo]);
                    continue;
                }
                _ => anyhow::bail!(tr("Touche de macro non prise en charge")),
            };
            if down {
                ensure!(!pressed.contains(&key), tr("Double appui sans relâchement"));
                pressed.push(key);
            } else {
                let index = pressed
                    .iter()
                    .position(|k| *k == key)
                    .context(tr("Relâchement sans appui"))?;
                pressed.swap_remove(index);
            }
            let state = if down { 0x80 } else { 0x40 };
            data.extend([state | kind, value, 0, hi, lo]);
        }
        ensure!(
            pressed.is_empty(),
            tr("Touches non relâchées dans la macro")
        );
        let count = (data.len() - 32) / 5;
        ensure!(
            count <= MAX_EVENTS,
            tr("Plus de 70 événements (deux par cran de molette)")
        );
        data[31] = count as u8;
        data.push(checksum(&data[31..]));
        Ok(data)
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        ensure!(
            data.starts_with(&MACRO_HEADER),
            tr("En-tête de macro inconnu")
        );
        let mut raw = events::<5>(&data[31..], MAX_EVENTS)?.iter();
        let mut steps = Vec::new();
        while let Some(e) = raw.next() {
            let key = match e[0] & 7 {
                kind @ (0 | 1) => Key::Keyboard(keyboard_usage(kind, e[1])?),
                2 => Key::Media(e[1]),
                4 => Key::Mouse(e[1]),
                6 => {
                    raw.next().context(tr("Cran de molette incomplet"))?;
                    if e[1] == 1 {
                        Key::WheelUp
                    } else {
                        Key::WheelDown
                    }
                }
                _ => anyhow::bail!(tr("Type d’événement inconnu")),
            };
            steps.push(Step {
                key,
                down: e[0] == 6 || e[0] & 0x80 != 0,
                delay_ms: u16::from_be_bytes([e[3], e[4]]),
            });
        }
        let result = Self { steps };
        ensure!(
            data.starts_with(&result.encode()?),
            tr("Macro non réversible")
        );
        Ok(result)
    }
}

fn button_addr(i: usize) -> u16 {
    96 + 4 * i as u16
}

fn shortcut_addr(i: usize) -> u16 {
    256 + 32 * i as u16
}

fn macro_addr(i: usize) -> u16 {
    768 + 384 * i as u16
}

fn blank(bytes: &[u8]) -> bool {
    bytes.iter().all(|&b| b == 0) || bytes.iter().all(|&b| b == 0xff)
}

fn empty_list(bytes: &[u8]) -> bool {
    matches!(bytes, [0, 0 | 0x55 | 0xff, tail @ ..] if tail.iter().all(|b| matches!(b, 0 | 0xff)))
}

fn read_shortcut(bus: &mut impl Bus, i: usize, write_len: usize) -> Result<Slot<Shortcut>> {
    let addr = shortcut_addr(i);
    let mut raw = bus.read::<10>(READ, addr)?.to_vec();
    if matches!(raw[0], 3..=6) || write_len > 10 {
        raw.extend(bus.read::<10>(READ, addr + 10)?);
    }
    if blank(&raw) || empty_list(&raw) {
        return Ok(Slot::Empty);
    }
    Ok(match Shortcut::decode(&raw) {
        Ok(shortcut) => Slot::Known(shortcut),
        Err(_) => Slot::Unknown(raw),
    })
}

fn read_macro(bus: &mut impl Bus, i: usize, write_len: usize) -> Result<Slot<Macro>> {
    let addr = macro_addr(i);
    let probe = bus.read::<10>(READ, addr + 30)?;
    let count = usize::from(probe[1]);
    let empty = blank(&probe) || (probe[0] == 0xff && empty_list(&probe[1..]));
    if empty && write_len == 0 {
        return Ok(Slot::Empty);
    }
    if !empty && !(1..=MAX_EVENTS).contains(&count) {
        return Ok(Slot::Unknown(probe.to_vec()));
    }
    let len = if empty { write_len } else { 33 + 5 * count };
    let mut raw = Vec::with_capacity(384);
    for offset in [0, 10, 20] {
        raw.extend(bus.read::<10>(READ, addr + offset)?);
    }
    raw.extend(probe);
    while raw.len() < len {
        let pos = addr + raw.len() as u16;
        if raw.len() == 380 {
            raw.extend(bus.read::<3>(READ, pos)?);
        } else {
            raw.extend(bus.read::<10>(READ, pos)?);
        }
    }
    raw.truncate(len);
    if empty && (blank(&raw) || (raw.starts_with(&MACRO_HEADER) && empty_list(&raw[31..]))) {
        return Ok(Slot::Empty);
    }
    Ok(match Macro::decode(&raw) {
        Ok(mac) => Slot::Known(mac),
        Err(_) => Slot::Unknown(raw),
    })
}

impl Bindings {
    pub fn read(bus: &mut impl Bus, button_count: usize) -> Result<Self> {
        let mut result = Self::default();
        for (i, slot) in result.shortcuts[..button_count].iter_mut().enumerate() {
            *slot = read_shortcut(bus, i, 0)?;
        }
        for (i, slot) in result.macros.iter_mut().enumerate() {
            *slot = read_macro(bus, i, 0)?;
        }
        Ok(result)
    }
}

impl<T> Slot<T> {
    fn editable<'a>(&self, new: &'a Self) -> Result<&'a T> {
        ensure!(
            !matches!(self, Self::Unknown(_)),
            tr("Emplacement inconnu protégé")
        );
        match new {
            Self::Known(value) => Ok(value),
            _ => anyhow::bail!(tr("Emplacement vide ou inconnu, effacement interdit")),
        }
    }
}

pub fn validate_changes(
    buttons: &[Action; 6],
    old: &Bindings,
    next: &[Action; 6],
    new: &Bindings,
) -> Result<()> {
    prepare(buttons, old, next, new).map(drop)
}

#[derive(Default)]
struct Pending {
    shortcuts: Vec<(usize, Vec<u8>)>,
    macros: Vec<(usize, Vec<u8>)>,
}

fn prepare(buttons: &[Action], old: &Bindings, next: &[Action], new: &Bindings) -> Result<Pending> {
    ensure!(
        buttons.len() == next.len() && (5..=6).contains(&buttons.len()),
        tr("Affectation non autorisée")
    );
    let mut pending = Pending::default();
    if buttons == next && old == new {
        return Ok(pending);
    }
    ensure!(
        buttons[0] == [1, 1, 0] && next[0] == buttons[0] && old.shortcuts[0] == new.shortcuts[0],
        tr("Le clic principal doit rester sur le bouton gauche.")
    );
    let mut targets = [false; MACRO_SLOTS];
    for (i, &action) in next.iter().enumerate() {
        let shortcut_changed = old.shortcuts[i] != new.shortcuts[i];
        ensure!(
            !shortcut_changed || action == SHORTCUT,
            crate::tf!("Raccourci non affecté au bouton {}", i + 1)
        );
        let id = usize::from(action[1]);
        let macro_changed = action[0] == 6 && old.macros.get(id) != new.macros.get(id);
        if buttons[i] == action && !shortcut_changed && !macro_changed {
            continue;
        }
        match action {
            SHORTCUT => {
                let shortcut = old.shortcuts[i].editable(&new.shortcuts[i])?;
                pending.shortcuts.push((i, shortcut.encode()?));
            }
            [6, _, 1..=MAX_LOOPS | 253..=255] => {
                ensure!(id < MACRO_SLOTS, tr("Numéro de macro invalide"));
                targets[id] = true;
            }
            [4, 3..=255, 0..=3] => (),
            _ => ensure!(
                simple_label(action).is_some(),
                tr("Affectation non autorisée")
            ),
        }
    }
    for (i, slot) in new.macros.iter().enumerate() {
        if targets[i] || old.macros[i] != *slot {
            let mac = old.macros[i].editable(slot)?;
            pending.macros.push((i, mac.encode()?));
        }
    }
    Ok(pending)
}

fn write_shortcut(bus: &mut impl Bus, i: usize, data: &[u8], replacing: bool) -> Result<()> {
    let addr = shortcut_addr(i);
    if data.len() == 8 {
        return bus.write_checked::<8>(addr, data.try_into()?);
    }
    if replacing {
        bus.write_checked(addr, [0])?;
    }
    match data.len() {
        14 => bus.write_checked::<4>(addr + 10, data[10..].try_into()?)?,
        20 => bus.write_checked::<10>(addr + 10, data[10..].try_into()?)?,
        _ => anyhow::bail!(tr("Taille de raccourci invalide")),
    }
    bus.write_checked::<10>(addr, data[..10].try_into()?)
}

fn write_macro(bus: &mut impl Bus, i: usize, data: &[u8], replacing: bool) -> Result<()> {
    let addr = macro_addr(i);
    if replacing {
        bus.write_checked(addr + 31, [0])?;
    } else {
        for offset in [0, 10, 20] {
            bus.write_checked::<10>(addr + offset as u16, data[offset..offset + 10].try_into()?)?;
        }
        bus.write_checked(addr + 30, [data[30], 0])?;
    }
    let (blocks, _) = data[32..data.len() - 1].as_chunks::<10>();
    for (j, &bytes) in blocks.iter().enumerate() {
        bus.write_checked(addr + 32 + 10 * j as u16, bytes)?;
    }
    bus.write_checked(addr + data.len() as u16 - 1, [data[data.len() - 1]])?;
    bus.write_checked(addr + 31, [data[31]])
}

pub fn write_changes(
    bus: &mut impl Bus,
    buttons: &[Action],
    old: &Bindings,
    next: &[Action],
    new: &Bindings,
) -> Result<()> {
    let pending = prepare(buttons, old, next, new)?;
    if buttons == next && old == new {
        return Ok(());
    }
    for (i, &button) in buttons.iter().enumerate() {
        ensure!(
            bus.read::<4>(READ, button_addr(i))? == record(button),
            tr("Boutons modifiés depuis la lecture")
        );
    }
    for &(i, ref bytes) in &pending.macros {
        ensure!(
            read_macro(bus, i, bytes.len())? == old.macros[i],
            crate::tf!("M{} modifiée ou protégée", i + 1)
        );
    }
    for &(i, ref bytes) in &pending.shortcuts {
        ensure!(
            read_shortcut(bus, i, bytes.len())? == old.shortcuts[i],
            crate::tf!("Raccourci {} modifié ou protégé", i + 1)
        );
    }
    for (i, bytes) in pending.macros {
        if new.macros[i] != old.macros[i] {
            write_macro(bus, i, &bytes, matches!(old.macros[i], Slot::Known(_)))?;
            ensure!(
                read_macro(bus, i, 0)? == new.macros[i],
                crate::tf!("M{} non confirmée", i + 1)
            );
        }
    }
    for (i, bytes) in pending.shortcuts {
        if new.shortcuts[i] != old.shortcuts[i] {
            write_shortcut(bus, i, &bytes, matches!(old.shortcuts[i], Slot::Known(_)))?;
            ensure!(
                read_shortcut(bus, i, 0)? == new.shortcuts[i],
                crate::tf!("Raccourci {} non confirmé", i + 1)
            );
        }
    }
    for (i, &action) in next.iter().enumerate() {
        if action != buttons[i] {
            bus.write_checked(button_addr(i), record(action))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{Frame, WRITE};
    use super::*;

    const BUTTONS: [Action; 6] = [
        [1, 1, 0],
        [1, 2, 0],
        [1, 4, 0],
        [1, 8, 0],
        [1, 16, 0],
        [2, 1, 0],
    ];

    struct Sim {
        mem: [u8; 5376],
        reads: usize,
        writes: Vec<u16>,
        ignore: Option<u16>,
        corrupt_on_commit: bool,
    }

    impl Sim {
        fn new() -> Self {
            let mut mem = [0xff; 5376];
            for (i, button) in BUTTONS.iter().enumerate() {
                mem[96 + 4 * i..100 + 4 * i].copy_from_slice(&record(*button));
            }
            Self {
                mem,
                reads: 0,
                writes: vec![],
                ignore: None,
                corrupt_on_commit: false,
            }
        }
    }

    impl Bus for Sim {
        fn exchange(&mut self, mut p: Frame) -> Result<Option<Frame>> {
            assert_eq!(p[0], 8);
            assert_eq!(checksum(&p), 0);
            let addr = u16::from_be_bytes([p[3], p[4]]);
            let start = usize::from(addr);
            let size = usize::from(p[5]);
            assert!((1..=10).contains(&size));
            let bytes = &mut self.mem[start..start + size];
            match p[1] {
                READ => {
                    self.reads += 1;
                    p[6..6 + size].copy_from_slice(bytes);
                    p[16] = checksum(&p[..16]);
                    Ok(Some(p))
                }
                WRITE => {
                    self.writes.push(addr);
                    if self.ignore != Some(addr) {
                        bytes.copy_from_slice(&p[6..6 + size]);
                    }
                    if self.corrupt_on_commit && addr == 799 && p[6] != 0 {
                        self.mem[801] ^= 1;
                    }
                    Ok(None)
                }
                _ => panic!("{}", tr("Commande inattendue")),
            }
        }
    }

    fn chord(modifiers: &[u8], key: u8) -> Shortcut {
        Shortcut::Keyboard {
            modifiers: modifiers.to_vec(),
            key,
        }
    }

    fn step(key: Key, down: bool, delay_ms: u16) -> Step {
        Step {
            key,
            down,
            delay_ms,
        }
    }

    fn wheel(n: usize) -> Macro {
        Macro {
            steps: vec![step(Key::WheelDown, true, 8); n],
        }
    }

    #[test]
    fn shortcut_vectors_and_hid_catalogue() {
        assert_eq!(
            chord(&[], 4).encode().unwrap(),
            [2, 129, 4, 0, 65, 4, 0, 137]
        );
        assert_eq!(
            chord(&[], 231).encode().unwrap(),
            [2, 128, 128, 0, 64, 128, 0, 147]
        );
        assert_eq!(
            Shortcut::Media(0x223).encode().unwrap(),
            [2, 130, 35, 2, 66, 35, 2, 69]
        );
        assert_eq!(
            chord(&[224, 225], 6).encode().unwrap(),
            [
                6, 128, 1, 0, 128, 2, 0, 129, 6, 0, 64, 1, 0, 64, 2, 0, 65, 6, 0, 251
            ]
        );
        assert_eq!((KEYS.len(), MEDIA.len()), (104, 20));
        for s in KEYS
            .iter()
            .map(|k| chord(&[], k.0))
            .chain(MEDIA.iter().map(|m| Shortcut::Media(m.0)))
            .chain([chord(&[225], 22), chord(&[227, 226], 40)])
        {
            let bytes = s.encode().unwrap();
            assert_eq!(Shortcut::decode(&bytes).unwrap(), s);
            for len in 0..bytes.len() {
                assert!(Shortcut::decode(&bytes[..len]).is_err());
            }
        }
    }

    #[test]
    fn rejects_noncanonical_shortcuts() {
        for invalid in [
            chord(&[], 0),
            chord(&[224], 225),
            chord(&[228], 5),
            chord(&[224, 224], 5),
            chord(&[224, 225, 226], 4),
            Shortcut::Media(0xffff),
        ] {
            assert!(invalid.encode().is_err());
        }
        let mut bytes = chord(&[224], 6).encode().unwrap();
        bytes.swap(7, 10);
        assert_eq!(checksum(&bytes), 0);
        assert!(Shortcut::decode(&bytes).is_err());
    }

    #[test]
    fn macro_vectors_and_corruption() {
        let mac = Macro {
            steps: vec![
                step(Key::Keyboard(224), true, 258),
                step(Key::Mouse(16), true, 1),
                step(Key::Mouse(16), false, 200),
                step(Key::Keyboard(224), false, 65535),
            ],
        };
        let raw = mac.encode().unwrap();
        assert_eq!(&raw[..9], &[8, 2, 2, 2, 2, 2, 2, 2, 2]);
        assert_eq!(&raw[9..31], &[255; 22]);
        assert_eq!(
            &raw[31..],
            &[
                4, 128, 1, 0, 1, 2, 132, 16, 0, 0, 1, 68, 16, 0, 0, 200, 64, 1, 0, 255, 255, 221
            ]
        );
        assert_eq!(Macro::decode(&raw).unwrap(), mac);
        for len in 0..raw.len() {
            assert!(Macro::decode(&raw[..len]).is_err());
        }
        for i in 0..raw.len() {
            let mut bad = raw.clone();
            bad[i] ^= 1;
            assert!(Macro::decode(&bad).is_err());
        }
        let mut scroll = wheel(1).encode().unwrap();
        assert_eq!(&scroll[31..], &[2, 6, 255, 0, 0, 8, 6, 0, 0, 0, 8, 56]);
        scroll[38] = 1;
        scroll[42] -= 1;
        assert_eq!(checksum(&scroll[31..]), 0);
        assert!(Macro::decode(&scroll).is_err());
    }

    #[test]
    fn macro_limits_and_key_balance() {
        assert_eq!(wheel(35).encode().unwrap().len(), 383);
        assert!(wheel(36).encode().is_err());
        assert!(wheel(0).encode().is_err());
        for key in [
            Key::Keyboard(4),
            Key::Keyboard(231),
            Key::Media(0xe9),
            Key::Mouse(1),
        ] {
            let down = step(key, true, 50);
            let up = step(key, false, 1);
            let mac = Macro {
                steps: vec![down, up],
            };
            assert_eq!(Macro::decode(&mac.encode().unwrap()).unwrap(), mac);
            for steps in [
                vec![up, down],
                vec![down],
                vec![down, down, up],
                vec![down, step(key, false, 0)],
            ] {
                assert!(Macro { steps }.encode().is_err());
            }
        }
        for key in [Key::Keyboard(2), Key::Mouse(3), Key::Media(1), Key::WheelUp] {
            let steps = vec![step(key, true, 1), step(key, false, 1)];
            assert!(Macro { steps }.encode().is_err());
        }
    }

    #[test]
    fn empty_variants_take_one_read_per_slot() {
        let mut bus = Sim::new();
        bus.mem[256..276].fill(0);
        bus.mem[288..308].fill(0);
        bus.mem[289] = 0x55;
        bus.mem[768..1152].fill(0);
        for start in [1152, 1536] {
            bus.mem[start..start + 31].copy_from_slice(&MACRO_HEADER);
            bus.mem[start + 31..start + 40].fill(0);
        }
        bus.mem[1536 + 32] = 0x55;
        let old = Bindings::read(&mut bus, 6).unwrap();
        assert_eq!(old, Bindings::default());
        assert_eq!(bus.reads, 18);
        write_changes(&mut bus, &BUTTONS, &old, &BUTTONS, &old).unwrap();
        assert_eq!(bus.reads, 18);
        assert!(bus.writes.is_empty());
        for i in 0..4 {
            assert_eq!(read_macro(&mut bus, i, 43).unwrap(), Slot::Empty);
        }
    }

    #[test]
    fn writes_only_targeted_records_and_activates_last() {
        let mut bus = Sim::new();
        let old = Bindings::read(&mut bus, 6).unwrap();
        let mut new = old.clone();
        new.macros[11] = Slot::Known(wheel(35));
        new.shortcuts[5] = Slot::Known(chord(&[224], 6));
        let mut next = BUTTONS;
        next[3] = [6, 11, 253];
        next[5] = SHORTCUT;
        write_changes(&mut bus, &BUTTONS, &old, &next, &new).unwrap();
        assert!(bus.writes.ends_with(&[5374, 5023, 426, 416, 108, 116]));
        assert_eq!(bus.mem[5375], 255);
        assert_eq!(bus.mem[5023], 70);
        assert!(bus.mem[430..4992].iter().all(|b| *b == 255));
        assert_eq!(Bindings::read(&mut bus, 6).unwrap(), new);
        assert_eq!(new.label(5, SHORTCUT), "Ctrl + C");
        bus.writes.clear();
        let mut edited = new.clone();
        edited.macros[11] = Slot::Known(wheel(1));
        write_changes(&mut bus, &next, &new, &next, &edited).unwrap();
        assert_eq!(bus.writes, [5023, 5024, 5034, 5023]);
        assert_eq!(Bindings::read(&mut bus, 6).unwrap(), edited);
        bus.writes.clear();
        write_changes(&mut bus, &next, &edited, &BUTTONS, &edited).unwrap();
        assert_eq!(bus.writes, [108, 116]);
        assert_eq!(Bindings::read(&mut bus, 6).unwrap(), edited);
    }

    #[test]
    fn unknown_and_corrupt_slots_survive_other_edits_and_json() {
        let mut bus = Sim::new();
        bus.mem[288] = 7;
        bus.mem[768 + 31] = 71;
        bus.mem[1152..1195].copy_from_slice(&wheel(1).encode().unwrap());
        bus.mem[1194] ^= 1;
        let old = Bindings::read(&mut bus, 6).unwrap();
        assert!(matches!(old.shortcuts[1], Slot::Unknown(_)));
        assert!(matches!(old.macros[0], Slot::Unknown(_)));
        assert!(matches!(old.macros[1], Slot::Unknown(_)));
        let json = serde_json::to_string(&old).unwrap();
        let mut new: Bindings = serde_json::from_str(&json).unwrap();
        assert_eq!(old, new);
        let mut next = BUTTONS;
        next[1] = [9, 164, 0];
        new.macros[1] = Slot::Known(wheel(2));
        assert!(write_changes(&mut bus, &BUTTONS, &old, &next, &new).is_err());
        assert!(bus.writes.is_empty());
        let before = bus.mem;
        write_changes(&mut bus, &BUTTONS, &old, &next, &old).unwrap();
        assert_eq!(bus.writes, [100]);
        assert_eq!(bus.mem[104..], before[104..]);
    }

    #[test]
    fn stale_or_apparently_empty_slots_block_the_whole_batch() {
        for addr in [96, 116, 416 + 16, 1152, 1152 + 31, 1152 + 42] {
            let mut bus = Sim::new();
            let old = Bindings::read(&mut bus, 6).unwrap();
            let mut new = old.clone();
            new.macros[0] = Slot::Known(wheel(1));
            new.macros[1] = Slot::Known(wheel(1));
            new.shortcuts[5] = Slot::Known(chord(&[224, 225], 6));
            let mut next = BUTTONS;
            next[5] = SHORTCUT;
            bus.mem[addr] = 42;
            assert!(write_changes(&mut bus, &BUTTONS, &old, &next, &new).is_err());
            assert!(bus.writes.is_empty());
        }
    }

    #[test]
    fn missing_readback_never_activates_macro() {
        let mut bus = Sim::new();
        bus.ignore = Some(800);
        let old = Bindings::default();
        let mut new = old.clone();
        new.macros[0] = Slot::Known(wheel(1));
        let mut next = BUTTONS;
        next[2] = [6, 0, 1];
        assert!(write_changes(&mut bus, &BUTTONS, &old, &next, &new).is_err());
        assert_eq!(bus.writes.last(), Some(&800));
        assert_eq!(bus.mem[799], 0);
        assert_eq!(bus.mem[104..108], record(BUTTONS[2]));
    }

    #[test]
    fn rechecks_full_sequence_before_binding_or_reusing_it() {
        let mut bus = Sim::new();
        bus.corrupt_on_commit = true;
        let old = Bindings::default();
        let mut new = old.clone();
        new.macros[0] = Slot::Known(wheel(1));
        let mut next = BUTTONS;
        next[4] = [6, 0, 1];
        assert!(write_changes(&mut bus, &BUTTONS, &old, &next, &new).is_err());
        assert_eq!(bus.writes.last(), Some(&799));
        bus.writes.clear();
        assert!(write_changes(&mut bus, &BUTTONS, &new, &next, &new).is_err());
        assert!(bus.writes.is_empty());
        bus.mem[801] ^= 1;
        write_changes(&mut bus, &BUTTONS, &new, &next, &new).unwrap();
        assert_eq!(bus.writes, [112]);
    }

    #[test]
    fn rejects_bad_targets_modes_and_erasure() {
        let old = Bindings::default();
        let mut new = old.clone();
        new.macros[0] = Slot::Known(wheel(1));
        let mut next = BUTTONS;
        for action in [
            [6, 12, 1],
            [6, 0, 0],
            [6, 0, 250],
            [6, 0, 252],
            [6, 1, 1],
            [4, 2, 2],
            [4, 5, 4],
            [9, 165, 0],
            [12, 1, 0],
            SHORTCUT,
        ] {
            next[2] = action;
            assert!(validate_changes(&BUTTONS, &old, &next, &new).is_err());
        }
        for action in ACTIONS.iter().chain(EXTRA_ACTIONS).map(|p| p.0).chain([
            [6, 0, 1],
            [6, 0, 249],
            [6, 0, 254],
            [4, 3, 0],
        ]) {
            next[2] = action;
            validate_changes(&BUTTONS, &old, &next, &new).unwrap();
        }
        assert!(validate_changes(&BUTTONS, &new, &BUTTONS, &old).is_err());
        next[2] = [6, 0, 252];
        assert!(validate_changes(&next, &old, &next, &new).is_err());
        next[2] = BUTTONS[2];
        next[0] = [0; 3];
        assert!(validate_changes(&BUTTONS, &old, &next, &new).is_err());
    }
}
