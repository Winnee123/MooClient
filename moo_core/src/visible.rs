//! One frame of first-person HUD annotations, local to this Windows session.
//! Pagefile-backed mapping, no world/player history. The agent is the sole
//! writer. Sequence changes let the HUD discard partially written frames.
use crate::{config::Config, grafico::*, hud, modules};
use std::{
    cell::RefCell,
    sync::atomic::{
        AtomicU32,
        Ordering::{AcqRel, Acquire, Relaxed, Release},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE, POINT, SIZE},
    Graphics::Gdi::{
        CreateBitmap, CreatePatternBrush, CreatePen, CreateSolidBrush, DeleteObject, Ellipse,
        FillRect, GetStockObject, GetTextExtentPoint32W, IntersectClipRect, PatBlt, Polygon,
        Polyline, RestoreDC, RoundRect, SaveDC, SelectObject, SetBkColor, SetBkMode, SetTextColor,
        DT_CENTER, DT_END_ELLIPSIS, FW_SEMIBOLD, HDC, HFONT, NULL_BRUSH, PS_SOLID, TRANSPARENT,
    },
    System::Memory::*,
};

const LIMIT: usize = 16_384;
const LEGACY_LIMIT: usize = 4_096;
const HEADER_WORDS: usize = 2;
pub(crate) const VISUALS: u32 = 0x1ff << 20;
const MAX_ROWS: usize = 50; // 48 markers, one notice and one status
const MAX_AGE: Duration = Duration::from_millis(300);
const INK: u32 = rgb(12, 13, 19);
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    V4,
    #[default]
    V5,
}

impl Page {
    fn capacity(self) -> usize {
        match self {
            Self::V4 => LEGACY_LIMIT,
            Self::V5 => LIMIT,
        }
    }

    fn words(self) -> usize {
        HEADER_WORDS + self.capacity() / 4
    }

    fn name(self, pid: u32) -> Vec<u16> {
        let prefix = match self {
            Self::V4 => r"Local\MooClient.Hud.v4",
            Self::V5 => r"Local\MooClient.Hud.v5",
        };
        a_utf16(&format!("{prefix}.{pid}"))
    }
}

struct View {
    mapping: MEMORY_MAPPED_VIEW_ADDRESS,
    handle: windows_sys::Win32::Foundation::HANDLE,
    page: Page,
    writable: bool,
}
impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(self.mapping);
            CloseHandle(self.handle);
        }
    }
}
impl View {
    fn new(pid: u32, page: Page, writer: bool) -> Option<Self> {
        let name = page.name(pid);
        let size = page.words() * 4;
        unsafe {
            let (handle, access) = if writer {
                (
                    CreateFileMappingW(
                        INVALID_HANDLE_VALUE,
                        std::ptr::null(),
                        PAGE_READWRITE,
                        0,
                        size as u32,
                        name.as_ptr(),
                    ),
                    FILE_MAP_WRITE,
                )
            } else {
                (
                    OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr()),
                    FILE_MAP_READ,
                )
            };
            if handle.is_null() {
                return None;
            }
            let view = MapViewOfFile(handle, access, 0, 0, size);
            if view.Value.is_null() {
                CloseHandle(handle);
                return None;
            }
            // Keep the section named so a HUD opened later can find it.
            Some(Self {
                mapping: view,
                handle,
                page,
                writable: writer,
            })
        }
    }
    fn data(&self) -> &[AtomicU32] {
        // Match the exact byte count passed to MapViewOfFile. A v4 mapping
        // must never be cast to a 16 KiB array, even for its two header words.
        unsafe { std::slice::from_raw_parts(self.mapping.Value.cast(), self.page.words()) }
    }
    fn write(&self, bytes: &[u8]) -> bool {
        if !self.writable || bytes.len() > self.page.capacity() {
            return false;
        }
        let d = self.data();
        let seq = d[0].load(Relaxed) | 1;
        d[0].swap(seq, AcqRel);
        let old_len = (d[1].load(Relaxed) as usize).min(self.page.capacity());
        d[1].store(bytes.len() as u32, Relaxed);
        // Clear any remaining labels when the new frame has fewer records.
        if bytes.len() < old_len {
            for word in &d[2 + bytes.len().div_ceil(4)..2 + old_len.div_ceil(4)] {
                word.store(0, Relaxed);
            }
        }
        for (dst, chunk) in d[2..].iter().zip(bytes.chunks(4)) {
            let mut buf = [0; 4];
            buf[..chunk.len()].copy_from_slice(chunk);
            dst.store(u32::from_le_bytes(buf), Relaxed);
        }
        d[0].store(seq.wrapping_add(1), Release);
        true
    }
    fn read(&self, last: u32) -> Option<(u32, String)> {
        let d = self.data();
        let seq = d[0].load(Acquire);
        if seq & 1 != 0 || seq == last {
            return None;
        }
        let n = d[1].load(Relaxed) as usize;
        if n > self.page.capacity() {
            return None;
        }
        let mut bytes = Vec::with_capacity(n + 3);
        for word in d[2..].iter().take(n.div_ceil(4)) {
            bytes.extend_from_slice(&word.load(Relaxed).to_le_bytes());
        }
        std::sync::atomic::fence(Acquire);
        if seq != d[0].load(Relaxed) {
            return None;
        }
        bytes.truncate(n);
        Some((seq, String::from_utf8(bytes).ok()?))
    }
}
thread_local! { static WRITER: RefCell<Option<View>> = const { RefCell::new(None) }; }

/// Called on the game thread by the packaged JNI runtime.
pub fn publish(bytes: &[u8]) -> bool {
    if bytes.len() > LIMIT || !bytes.is_ascii() {
        return false;
    }
    WRITER.with(|slot| {
        let mut view = slot.borrow_mut();
        if view.is_none() {
            *view = View::new(std::process::id(), Page::V5, true);
        }
        let Some(v) = view.as_ref() else {
            return false;
        };
        v.write(bytes)
    })
}

#[derive(Default)]
pub(crate) struct Screen {
    view: Option<View>,
    pid: u32,
    page: Page,
    last: u32,
    mask: u32,
    frame: String,
    received: Option<Instant>,
    retry: Option<Instant>,
}
impl Screen {
    #[cfg(test)]
    pub fn update(&mut self, pid: u32, permissions: u32, now: Instant) -> bool {
        self.update_for_protocol(pid, permissions, now, false)
    }

    /// Only the validated bridge report chooses the mapping. Never probe
    /// another version if this PID has no current frame on the selected page.
    pub(crate) fn update_for_protocol(
        &mut self,
        pid: u32,
        permissions: u32,
        now: Instant,
        legacy: bool,
    ) -> bool {
        let page = if legacy { Page::V4 } else { Page::V5 };
        let mask = permissions & (VISUALS | modules::extension("friends"));
        let changed = pid != self.pid || mask != self.mask || page != self.page;
        if changed {
            *self = Self {
                pid,
                page,
                mask,
                ..Default::default()
            };
        }
        if mask == 0 || pid == 0 {
            return changed;
        }
        if self.view.is_none() && self.retry.map_or(true, |retry| now >= retry) {
            self.view = View::new(pid, page, false);
            self.retry = Some(now + Duration::from_millis(100));
        }
        if let Some((seq, text)) = self.view.as_ref().and_then(|view| view.read(self.last)) {
            self.last = seq;
            // Only display data from a currently running publisher. A stalled
            // game must not leave old names or markers on the screen.
            let now_ms = crate::bridge::epoch_ms();
            if let Some((stamp, rows)) = text.split_once('\n') {
                if let Some(ms) = stamp
                    .parse::<u64>()
                    .ok()
                    .filter(|ms| now_ms.abs_diff(*ms) <= MAX_AGE.as_millis() as u64)
                {
                    self.received = Some(
                        now.checked_sub(Duration::from_millis(now_ms.saturating_sub(ms)))
                            .unwrap_or(now),
                    );
                    if rows != self.frame {
                        self.frame = rows.to_owned();
                        return true;
                    }
                }
            }
        }
        if !self.frame.is_empty()
            && self
                .received
                .is_some_and(|ts| now.saturating_duration_since(ts) > MAX_AGE)
        {
            self.frame.clear();
            self.received = None;
            return true;
        }
        changed
    }
    pub(crate) fn status(&self) -> Option<&str> {
        if self.received.is_some_and(|ts| ts.elapsed() > MAX_AGE) {
            return None;
        }
        self.frame.lines().take(MAX_ROWS).find_map(|line| {
            let row = parse(line)?;
            (row.kind == "status" && row.dims == [0; 4] && !row.label.is_empty())
                .then_some(row.label)
        })
    }

    pub(crate) fn preview(id: &str) -> Self {
        let rows = match id {
            "name_tags" => {
                "player,5000,8800,1200,200,Alex,36,16|20|[Blue] Alex|Iron sword|Speed II|0|1"
            }
            "player_esp" => "player,5000,5900,1600,5850,Alex,36,14|20|[Blue] Alex|||0|0",
            "pointers" => "player,5000,2700,700,300,Alex,36,14|20|Alex|||0|0",
            "item_esp" => "item,5000,6500,1250,3000,Apple,24,260|3",
            "block_esp" => "block,5000,6500,1650,4200,Stone,9",
            "chest_esp" => "chest,5000,6500,2000,3700,Chest,38,chest|1",
            "indicators" => "projectile,5000,8300,0,0,Arrow,33,arrow|2",
            "ping_fix" => "ping,0,0,0,0,42",
            "trajectories" => concat!(
                "point,1200,7400,0,0,aim\npoint,2100,5400,0,0,0\npoint,3100,3800,0,0,0\n",
                "point,4100,2900,0,0,0\npoint,5100,2700,0,0,0\npoint,6100,3300,0,0,0\n",
                "point,7100,4400,0,0,0\npoint,8000,6000,0,0,0\npoint,8800,7800,0,0,target"
            ),
            _ => return Self::default(),
        };
        Self {
            mask: modules::extension(id),
            frame: rows.to_owned(),
            ..Self::default()
        }
    }

    pub(crate) fn preview_for(id: &str, key: &str) -> Self {
        // The same type and switches as in a live frame, without reading the game.
        let kind = key.strip_suffix("_color").unwrap_or(key);
        let frame = match id {
            "name_tags" if key == "animals" || key.starts_with("animal_") => {
                "animal,5000,8800,1200,200,Cow,36,8|10|Cow||Speed||".to_owned()
            }
            "name_tags" if key == "mobs" || key.starts_with("mob_") => {
                "mob,5000,8800,1200,200,Zombie,36,14|20|Zombie||Weakness||".to_owned()
            }
            "chest_esp" => {
                let (label, open) = match kind {
                    "chest" => ("Chest", 1),
                    "trapped" => ("Trapped", 1),
                    "ender" => ("Ender", 1),
                    "hopper" => ("Hopper", 0),
                    "furnace" => ("Furnace", 0),
                    "dispenser" => ("Dispenser", 0),
                    "dropper" => ("Dropper", 0),
                    _ => return Self::preview(id),
                };
                format!("chest,5000,6500,2000,3700,{label},38,{kind}|{open}")
            }
            "indicators" => {
                let kind = if key == "uncommon_color" {
                    "potion"
                } else {
                    kind
                };
                let label = match kind {
                    "arrow" => "Arrow",
                    "pearl" => "Pearl",
                    "potion" => "Potion",
                    "egg" => "Egg",
                    "snowball" => "Snowball",
                    "fireball" => "Fireball",
                    _ => return Self::preview(id),
                };
                format!("projectile,5000,8300,0,0,{label},33,{kind}|2")
            }
            _ => return Self::preview(id),
        };
        Self {
            mask: modules::extension(id),
            frame,
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(crate) fn sample(rows: &str) -> Self {
        Self {
            mask: VISUALS,
            frame: rows.to_owned(),
            ..Default::default()
        }
    }

    pub unsafe fn draw(&self, hdc: HDC, w: i32, h: i32, tema: &Tema, cfg: &Config) {
        if w < 32 || h < 24 || self.frame.is_empty() || self.mask == 0 {
            return;
        }
        let saved = SaveDC(hdc);
        if saved == 0 {
            return;
        }
        // Also clips the standalone previews in the settings panel.
        IntersectClipRect(hdc, 0, 0, w, h);
        SetBkMode(hdc, TRANSPARENT as i32);
        let settings = &cfg.visuales;
        let color = |id| visible_color(settings.color(id, tema.acento));
        let size = |id, key, lo, hi| settings.get(id, key).clamp(lo, hi) as i32;
        let mut labels = Vec::new();
        let mut previous = None;
        let mut rows: Vec<_> = self.frame.lines().take(MAX_ROWS).map(parse).collect();
        if self.mask & modules::extension("item_esp") != 0 && settings.on("item_esp", "group") {
            group_items(&mut rows, w, h, settings.get("item_esp", "range"));
        }
        for row in rows {
            let Some(row) = row else {
                previous = None;
                continue;
            };
            // Only connect consecutive, verified trajectory samples in this frame.
            if row.kind != "point" || row.label == "aim" {
                previous = None;
            }
            let active = |id: &str| {
                self.mask & modules::extension(id) != 0
                    && in_range(row.distance, || settings.get(id, "range"))
            };
            let [u, v, width, height] = row.dims;
            let (x, y) = ((u * w / 10000).min(w - 1), (v * h / 10000).min(h - 1));
            let (dx, dy) = ((width * w / 20000).max(4), (height * h / 20000).max(4));
            let bounds = Caja::nueva(x - dx, y - dy, x + dx, y + dy);
            match row.kind {
                "player" | "mob" | "animal" => {
                    let actor = match row.detail {
                        Detail::Actor(info) => info,
                        _ => Living::default(),
                    };
                    let player = row.kind == "player";
                    let mut name = if self.mask & modules::extension("name_tags") != 0 {
                        row.name_tag(actor, cfg, color("name_tags"), bounds)
                    } else {
                        None
                    };
                    if player && active("player_esp") && row.player_allowed(actor, cfg) {
                        let id = "player_esp";
                        let tint = color(id);
                        let frame = if settings.on(id, "normal") {
                            bounds
                        } else {
                            expand(bounds, 3)
                        };
                        density(hdc, frame, tint, settings.get(id, "fill"));
                        if settings.on(id, "box") {
                            actor_frame(
                                hdc,
                                frame,
                                tint,
                                size(id, "width", 1, 4),
                                settings.get(id, "style"),
                            );
                        }
                        if settings.on(id, "health") && actor.maximum > 0 {
                            health_bar(hdc, frame, actor);
                        }
                        if name.is_none() && settings.on(id, "name") && !row.label.is_empty() {
                            let label = row.name(actor, settings.on(id, "display"));
                            let mut tag = Label::new(frame, label.to_owned(), tint);
                            if !settings.on(id, "background") {
                                tag.opacity = 0;
                            }
                            name = Some(tag);
                        }
                    }
                    if let Some(label) = name {
                        labels.push(label);
                    }
                    if player && active("pointers") {
                        let id = "pointers";
                        let r = size(id, "size", 3, 12);
                        let offset = (r + 5) * size(id, "radius", 25, 200) / 100;
                        let y = (bounds.b + offset).min((h - r - 2).max(r));
                        let mut tint = color(id);
                        if settings.on(id, "fade") {
                            if let Some(d) = row.distance {
                                let range = settings.get(id, "range").max(1) * 10;
                                tint = mezclar_ref(
                                    tint,
                                    INK,
                                    (u64::from(d) * 145 / u64::from(range)).min(145) as u8,
                                );
                            }
                        }
                        if settings.get(id, "style") == 1 {
                            shape(
                                hdc,
                                &[
                                    pt(x - r, y + r),
                                    pt(x, y - r),
                                    pt(x + r, y + r),
                                    pt(x, y + r / 2),
                                ],
                                tint,
                            );
                        } else {
                            dot(hdc, x, y, r, tint);
                        }
                        if settings.on(id, "distance") && row.distance.is_some() {
                            let mut tag = Label::new(
                                Caja::nueva(x - r, y - r, x + r, y + r),
                                distance_text("", row.distance),
                                tint,
                            );
                            tag.below = true;
                            labels.push(tag);
                        }
                    }
                }
                "item" | "block" | "chest" => {
                    let id = match row.kind {
                        "block" => "block_esp",
                        "chest" => "chest_esp",
                        _ => "item_esp",
                    };
                    if !active(id) {
                        continue;
                    }
                    let mut tint = color(id);
                    let mut label = row.text(false);
                    let mut highlight = false;
                    match row.kind {
                        "item" => {
                            if !row.item_allowed(cfg) {
                                continue;
                            }
                            if let Detail::Item { count, .. } = row.detail {
                                if count > 1 {
                                    label.push_str(&format!("  ×{count}"));
                                }
                            }
                        }
                        "block" => {
                            if settings.on(id, "tracer") {
                                stroke(hdc, &[pt(w / 2, h - 2), pt(x, bounds.b)], tint, 1);
                            }
                            density(
                                hdc,
                                bounds,
                                visible_color(settings.color_for(id, "fill_color", tema.acento)),
                                settings.get(id, "fill"),
                            );
                        }
                        _ => {
                            let (kind, open) = match row.detail {
                                Detail::Storage { kind, open } => (kind, open),
                                _ => ("chest", false),
                            };
                            if !settings.on(id, kind) {
                                continue;
                            }
                            if kind != "chest" {
                                tint = visible_color(settings.color_for(
                                    id,
                                    &format!("{kind}_color"),
                                    tema.acento,
                                ));
                            }
                            highlight = open && settings.on(id, "open");
                            if highlight {
                                label.push_str("  [open]");
                            }
                        }
                    }
                    let style = settings.get(id, "style");
                    if style != 1 {
                        frame_box(hdc, bounds, tint, size(id, "width", 1, 4), false);
                        if highlight {
                            dot(hdc, bounds.r, bounds.t, 4, rgb(250, 247, 211));
                        }
                    }
                    if style != 2 && !label.is_empty() {
                        if settings.on(id, "distance") {
                            label = if row.distance.is_none() {
                                row.text(true)
                            } else {
                                distance_text(&label, row.distance)
                            };
                        }
                        let mut tag = Label::new(bounds, label, tint);
                        if id == "item_esp" {
                            tag.font = scaled_size(cfg, id, row.distance);
                        }
                        labels.push(tag);
                    }
                }
                "point" if self.mask & modules::extension("trajectories") != 0 => {
                    let id = "trajectories";
                    let tint = color(id);
                    let radius = size(id, "size", 1, 6);
                    let current = pt(x, y);
                    let line = settings.get(id, "style") == 1;
                    if line {
                        if let Some(start) = previous {
                            stroke(hdc, &[start, current], tint, radius);
                        }
                    }
                    if matches!(row.label, "aim" | "target") {
                        let key = if row.label == "aim" {
                            "aim_color"
                        } else {
                            "target_color"
                        };
                        dot(
                            hdc,
                            x,
                            y,
                            radius + 2,
                            visible_color(settings.color_for(id, key, tema.acento)),
                        );
                    } else if !line || previous.is_none() {
                        dot(hdc, x, y, radius, tint);
                    }
                    previous = (row.label != "target").then_some(current);
                }
                "projectile" if active("indicators") => {
                    let id = "indicators";
                    // The six/seven-field protocol only sent incoming projectiles.
                    let (kind, level) = match row.detail {
                        Detail::Projectile { kind, level } => (kind, level),
                        _ => ("", 1),
                    };
                    if level < settings.get(id, "mode")
                        || (!kind.is_empty() && !settings.on(id, kind))
                    {
                        continue;
                    }
                    let r = size(id, "size", 3, 12);
                    let y = (y - (r + 4) * size(id, "radius", 25, 200) / 100).max(r + 2);
                    let tint = if matches!(kind, "pearl" | "potion" | "fireball") {
                        visible_color(settings.color_for(id, "uncommon_color", tema.acento))
                    } else {
                        color(id)
                    };
                    shape(
                        hdc,
                        &[
                            pt(x, y - r - 1),
                            pt(x + r + 1, y),
                            pt(x, y + r + 1),
                            pt(x - r - 1, y),
                        ],
                        tint,
                    );
                    if level == 2 {
                        dot(hdc, x, y, (r / 3).max(1), rgb(255, 255, 255));
                    }
                    let base = if settings.on(id, "label") {
                        row.label
                    } else {
                        ""
                    };
                    let label = if settings.on(id, "distance") {
                        distance_text(base, row.distance)
                    } else {
                        base.to_owned()
                    };
                    if !label.is_empty() {
                        labels.push(Label::new(
                            Caja::nueva(x - r, y - r, x + r, y + r),
                            label,
                            tint,
                        ));
                    }
                }
                "ping" if self.mask & modules::extension("ping_fix") != 0 => {
                    if let Ok(ms) = row.label.parse::<u32>() {
                        let x = match settings.get("ping_fix", "position") {
                            1 => w / 2,
                            2 => 10,
                            _ => w - 10,
                        };
                        labels.push(Label::new(
                            Caja::nueva(x, h - 6, x, h - 6),
                            format!("{ms} ms"),
                            tema.acento_claro,
                        ));
                    }
                }
                "notice" if self.mask & modules::extension("friends") != 0 => {
                    labels.push(Label::new(
                        Caja::nueva(w / 2, h * 3 / 4, w / 2, h * 3 / 4),
                        row.label.to_owned(),
                        tema.acento_claro,
                    ));
                }
                _ => (),
            }
        }
        if !labels.is_empty() {
            let mut occupied = Vec::new();
            if self.pid != 0 {
                let layout = hud::layout_hud(w, h, cfg);
                if cfg.watermark {
                    occupied.push(layout.watermark);
                }
                if cfg.arraylist {
                    occupied.push(layout.arraylist);
                }
                if cfg.keystrokes {
                    occupied.push(layout.keystrokes);
                }
                if cfg.activo("debug") {
                    occupied.push(layout.debug);
                }
                occupied.push(Caja::nueva(w / 2 - 8, h / 2 - 8, w / 2 + 8, h / 2 + 8));
            }
            for label in labels {
                label.paint(hdc, w, h, &mut occupied);
            }
        }
        RestoreDC(hdc, saved);
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Living<'a> {
    hp: u32,
    maximum: u32,
    display: &'a str,
    equipment: &'a str,
    effects: &'a str,
    team: bool,
    strength: bool,
    flags: u32,
}

impl Living<'_> {
    fn bot(self) -> bool {
        self.flags & 1 != 0
    }
    fn friend(self) -> bool {
        self.flags & 2 != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Detail<'a> {
    Basic,
    Actor(Living<'a>),
    Item { id: u32, count: u32 },
    Storage { kind: &'a str, open: bool },
    Projectile { kind: &'a str, level: u32 },
}

fn number(text: &str) -> Option<u32> {
    if text.bytes().all(|ch| ch.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

fn flag(text: &str) -> Option<bool> {
    match text {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

fn detail<'a>(kind: &str, value: &'a str) -> Option<Detail<'a>> {
    if value.len() > 384 || !value.bytes().all(|b| (32..=126).contains(&b)) {
        return None;
    }
    let mut fields = value.split('|');
    let parsed = match kind {
        "player" | "mob" | "animal" => {
            // Optional reflection fields can be blank even for an otherwise
            // valid sample. Unknown health must never look like zero health.
            let (hp, maximum) = (fields.next()?, fields.next()?);
            let (hp, maximum) = if hp.is_empty() || maximum.is_empty() {
                (0, 0)
            } else {
                (number(hp)?, number(maximum)?)
            };
            let optional_flag = |text: &str| {
                if text.is_empty() {
                    Some(false)
                } else {
                    flag(text)
                }
            };
            Detail::Actor(Living {
                hp,
                maximum,
                display: fields.next()?,
                equipment: fields.next()?,
                effects: fields.next()?,
                team: optional_flag(fields.next()?)?,
                strength: optional_flag(fields.next()?)?,
                flags: match fields.next() {
                    Some(value) if kind == "player" => number(value).filter(|n| *n <= 3)?,
                    Some(_) => return None,
                    None => 0,
                },
            })
        }
        "item" => Detail::Item {
            id: number(fields.next()?).filter(|n| *n > 0)?,
            count: number(fields.next()?).filter(|n| *n > 0)?,
        },
        "chest" => {
            let kind = fields.next()?;
            if !matches!(
                kind,
                "chest" | "trapped" | "ender" | "hopper" | "furnace" | "dispenser" | "dropper"
            ) {
                return None;
            }
            Detail::Storage {
                kind,
                open: flag(fields.next()?)?,
            }
        }
        "projectile" => {
            let kind = fields.next()?;
            if !matches!(
                kind,
                "arrow" | "pearl" | "potion" | "egg" | "snowball" | "fireball"
            ) {
                return None;
            }
            Detail::Projectile {
                kind,
                level: number(fields.next()?).filter(|n| *n <= 2)?,
            }
        }
        _ => return None,
    };
    fields.next().is_none().then_some(parsed)
}

#[derive(Clone, Copy)]
struct Row<'a> {
    kind: &'a str,
    dims: [i32; 4],
    label: &'a str,
    distance: Option<u32>,
    detail: Detail<'a>,
}

fn distance_text(label: &str, distance: Option<u32>) -> String {
    match distance {
        Some(d) => {
            let space = if label.is_empty() { "" } else { "  " };
            format!("{label}{space}{}.{} m", d / 10, d % 10)
        }
        None => label.to_owned(),
    }
}

fn listed(list: &str, name: &str, id: Option<u32>) -> bool {
    list.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .any(|s| s.eq_ignore_ascii_case(name) || id.is_some_and(|n| number(s) == Some(n)))
}

fn scaled_size(cfg: &Config, id: &str, distance: Option<u32>) -> i32 {
    let base = cfg.visuales.get(id, "size").clamp(11, 20) as i32;
    if let Some(d) = distance.filter(|_| cfg.visuales.on(id, "auto_scale")) {
        // Compensate for distant targets without shrinking near-field text.
        return (base + d.min(640).div_ceil(80) as i32).min(20);
    }
    base
}

impl<'a> Row<'a> {
    fn name(&self, actor: Living<'a>, display: bool) -> &'a str {
        // A blank label from the game must never be recovered from its metadata.
        if !self.label.is_empty() && display && !actor.display.is_empty() {
            actor.display
        } else {
            self.label
        }
    }

    fn player_allowed(&self, actor: Living<'_>, cfg: &Config) -> bool {
        let s = &cfg.visuales;
        let id = "player_esp";
        if (s.on(id, "hide_bots") && actor.bot())
            || (s.on(id, "enemy") && (actor.team || actor.friend()))
        {
            return false;
        }
        if s.on(id, "listed") || (s.on(id, "priority") && !actor.friend()) {
            return listed(s.texto(id, "names"), self.label, None);
        }
        true
    }

    fn item_allowed(&self, cfg: &Config) -> bool {
        let item = match self.detail {
            Detail::Item { id, .. } => Some(id),
            _ => None,
        };
        !cfg.visuales.on("item_esp", "whitelist")
            || listed(cfg.visuales.texto("item_esp", "allowed"), self.label, item)
    }

    fn name_tag(&self, actor: Living<'a>, cfg: &Config, color: u32, bounds: Caja) -> Option<Label> {
        let id = "name_tags";
        let s = &cfg.visuales;
        let (group, health, distance, effects, range) = match self.kind {
            "player" => ("players", "health", "distance", "effects", "range"),
            "mob" => (
                "mobs",
                "mob_health",
                "mob_distance",
                "mob_effects",
                "mob_range",
            ),
            "animal" => (
                "animals",
                "animal_health",
                "animal_distance",
                "animal_effects",
                "animal_range",
            ),
            _ => return None,
        };
        let player = self.kind == "player";
        if self.label.is_empty()
            || !s.on(id, group)
            || !in_range(self.distance, || s.get(id, range))
            || (player && s.on(id, "hide_bots") && actor.bot())
        {
            return None;
        }
        let mut caption = self.name(actor, s.on(id, "display")).to_owned();
        if s.on(id, health) && actor.maximum > 0 {
            caption.push_str(&format!("  {}/{} HP", actor.hp, actor.maximum));
        }
        if player && s.on(id, "strength") && actor.strength {
            caption.push_str("  STR");
        }
        if s.on(id, distance) {
            caption = distance_text(&caption, self.distance);
        }
        for (enabled, value) in [
            (player && s.on(id, "equipment"), actor.equipment),
            (s.on(id, effects), actor.effects),
        ] {
            if enabled && !value.is_empty() {
                caption.push('\n');
                caption.push_str(&value.replace('+', " · "));
            }
        }
        let mut result = Label::new(bounds, caption, color);
        result.font = scaled_size(cfg, id, self.distance);
        result.opacity = if s.on(id, "background") {
            s.get(id, "opacity").min(100)
        } else {
            0
        };
        Some(result)
    }

    fn text(&self, show_distance: bool) -> String {
        // Older publishers added the distance to the block name itself.
        let mut label = self.label;
        if matches!(self.kind, "block" | "chest") && (!show_distance || self.distance.is_some()) {
            if let Some((base, suffix)) = label.rsplit_once("  ") {
                if suffix
                    .strip_suffix(" m")
                    .and_then(|s| s.parse::<f32>().ok())
                    .is_some()
                {
                    label = base;
                }
            }
        }
        distance_text(label, self.distance.filter(|_| show_distance))
    }
}

// Only combine matching visible samples, at similar depth and close in screen space.
// Preserve the first marker rather than inventing a location between two items.
fn group_items(rows: &mut [Option<Row<'_>>], w: i32, h: i32, range: u32) {
    for i in 0..rows.len() {
        let (before, rest) = rows.split_at_mut(i);
        let Some(candidate) = rest[0] else {
            continue;
        };
        let Detail::Item { id, count } = candidate.detail else {
            continue;
        };
        let Some(d) = candidate
            .distance
            .filter(|_| in_range(candidate.distance, || range))
        else {
            continue;
        };
        for other in before.iter_mut().flatten() {
            let Detail::Item {
                id: other_id,
                count: total,
            } = &mut other.detail
            else {
                continue;
            };
            if *other_id != id
                || !other.label.eq_ignore_ascii_case(candidate.label)
                || !other.distance.is_some_and(|other_d| {
                    other_d.abs_diff(d) <= 15 && in_range(Some(other_d), || range)
                })
            {
                continue;
            }
            let dx = i64::from(candidate.dims[0] - other.dims[0]) * i64::from(w) / 10000;
            let dy = i64::from(candidate.dims[1] - other.dims[1]) * i64::from(h) / 10000;
            if dx * dx + dy * dy <= 24 * 24 {
                *total = total.saturating_add(count);
                rest[0] = None;
                break;
            }
        }
    }
}

fn parse(row: &str) -> Option<Row<'_>> {
    let mut fields = row.split(',');
    let kind = fields.next()?;
    let mut dims = [0; 4];
    for d in &mut dims {
        *d = fields
            .next()?
            .parse()
            .ok()
            .filter(|n| (0..=10000).contains(n))?;
    }
    let label = fields.next()?;
    let distance = match fields.next() {
        None => None,
        Some(value)
            if matches!(
                kind,
                "player" | "mob" | "animal" | "item" | "block" | "chest" | "projectile"
            ) =>
        {
            Some(number(value)?)
        }
        _ => return None,
    };
    let detail = match fields.next() {
        Some(value) => detail(kind, value)?,
        None => Detail::Basic,
    };
    if fields.next().is_some()
        || label.len() > 48
        || !label.bytes().all(|b| (32..=126).contains(&b))
    {
        return None;
    }
    Some(Row {
        kind,
        dims,
        label,
        distance,
        detail,
    })
}

fn in_range(tenths: Option<u32>, range: impl FnOnce() -> u32) -> bool {
    tenths.is_none_or(|distance| distance <= range().saturating_mul(10))
}

// Magenta is the transparent color key of the standalone Win32 overlay.
fn visible_color(color: u32) -> u32 {
    if color == rgb(255, 0, 255) {
        rgb(254, 0, 255)
    } else {
        color
    }
}

fn pt(x: i32, y: i32) -> POINT {
    POINT { x, y }
}

fn expand(rect: Caja, margin: i32) -> Caja {
    Caja::nueva(
        rect.l - margin,
        rect.t - margin,
        rect.r + margin,
        rect.b + margin,
    )
}

unsafe fn solid(hdc: HDC, rect: Caja, color: u32) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, &rect.rect(), brush);
    DeleteObject(brush);
}

// A color-keyed window cannot blend with the game behind it. An ordered
// monochrome brush covers a fraction of the pixels, preserving all other pixels.
unsafe fn density(hdc: HDC, rect: Caja, color: u32, percent: u32) {
    if percent == 0 {
        return;
    }
    if percent >= 100 {
        solid(hdc, rect, color);
        return;
    }
    const BAYER: [[u8; 8]; 8] = [
        [0, 48, 12, 60, 3, 51, 15, 63],
        [32, 16, 44, 28, 35, 19, 47, 31],
        [8, 56, 4, 52, 11, 59, 7, 55],
        [40, 24, 36, 20, 43, 27, 39, 23],
        [2, 50, 14, 62, 1, 49, 13, 61],
        [34, 18, 46, 30, 33, 17, 45, 29],
        [10, 58, 6, 54, 9, 57, 5, 53],
        [42, 26, 38, 22, 41, 25, 37, 21],
    ];
    let threshold = (percent * 64 + 50) / 100;
    let mut mask = [0u16; 8]; // Monochrome bitmap scanlines are word-aligned.
    for (y, row) in BAYER.iter().enumerate() {
        for (x, &order) in row.iter().enumerate() {
            if u32::from(order) < threshold {
                mask[y] |= 0x80 >> x;
            }
        }
    }
    let bitmap = CreateBitmap(8, 8, 1, 1, mask.as_ptr().cast());
    if bitmap.is_null() {
        return;
    }
    let brush = CreatePatternBrush(bitmap);
    DeleteObject(bitmap);
    if brush.is_null() {
        return;
    }
    let old = SelectObject(hdc, brush);
    // Clear only the covered pixels, then add the chosen color there.
    let text = SetTextColor(hdc, 0xffffff);
    let back = SetBkColor(hdc, 0);
    PatBlt(hdc, rect.l, rect.t, rect.ancho(), rect.alto(), 0x00A000C9);
    SetTextColor(hdc, 0);
    SetBkColor(hdc, color);
    PatBlt(hdc, rect.l, rect.t, rect.ancho(), rect.alto(), 0x00FA0089);
    SetTextColor(hdc, text);
    SetBkColor(hdc, back);
    SelectObject(hdc, old);
    DeleteObject(brush);
}

unsafe fn health_bar(hdc: HDC, bounds: Caja, actor: Living<'_>) {
    let fraction = actor.hp.min(actor.maximum) as f64 / actor.maximum as f64;
    let height = (fraction * f64::from(bounds.alto())).round() as i32;
    let x = if bounds.l >= 7 {
        bounds.l - 6
    } else {
        bounds.r + 3
    };
    solid(
        hdc,
        Caja::nueva(x - 1, bounds.t - 1, x + 4, bounds.b + 1),
        INK,
    );
    if height > 0 {
        let tint = mezclar_ref(
            rgb(249, 80, 85),
            rgb(91, 237, 144),
            (fraction * 255.0) as u8,
        );
        solid(
            hdc,
            Caja::nueva(x, bounds.b - height, x + 3, bounds.b),
            tint,
        );
    }
}

unsafe fn rounded(hdc: HDC, rect: Caja, tint: u32, width: i32, radius: i32) {
    let old = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    for (color, g) in [(INK, width + 2), (tint, width)] {
        let pen = CreatePen(PS_SOLID, g, color);
        let prev = SelectObject(hdc, pen);
        if radius == 0 {
            Ellipse(hdc, rect.l, rect.t, rect.r, rect.b);
        } else {
            RoundRect(hdc, rect.l, rect.t, rect.r, rect.b, radius, radius);
        }
        SelectObject(hdc, prev);
        DeleteObject(pen);
    }
    SelectObject(hdc, old);
}

unsafe fn actor_frame(hdc: HDC, frame: Caja, tint: u32, width: i32, style: u32) {
    let Caja { l, t, r, b } = frame;
    let (w, h) = (frame.ancho(), frame.alto());
    let g = width.min((w.min(h) / 3).max(1));
    match style {
        2 => {
            // Wireframe icon inside the visible bounds. No world geometry is inferred.
            let d = (w.min(h) / 5).clamp(2, 13);
            frame_box(hdc, Caja::nueva(l, t + d, r - d, b), tint, g, false);
            stroke(
                hdc,
                &[
                    pt(l, t + d),
                    pt(l + d, t),
                    pt(r, t),
                    pt(r, b - d),
                    pt(r - d, b),
                ],
                tint,
                g,
            );
            stroke(hdc, &[pt(r, t), pt(r - d, t + d)], tint, g);
        }
        3 => rounded(hdc, frame, tint, g, w.min(h)),
        4 => {
            // A schematic only, not a reconstructed pose.
            let joint = |u: i32, v: i32| pt(l + w * u / 100, t + h * v / 100);
            let head = (h / 9).min(w / 3).max(2);
            let x = (l + r) / 2;
            rounded(
                hdc,
                Caja::nueva(x - head, t, x + head, t + 2 * head),
                tint,
                g,
                0,
            );
            stroke(hdc, &[pt(x, t + 2 * head), joint(50, 60)], tint, g);
            stroke(
                hdc,
                &[joint(8, 54), joint(22, 30), joint(78, 30), joint(92, 54)],
                tint,
                g,
            );
            stroke(
                hdc,
                &[joint(20, 100), joint(50, 60), joint(80, 100)],
                tint,
                g,
            );
        }
        _ => frame_box(hdc, frame, tint, g, style == 1),
    }
}

unsafe fn dot(hdc: HDC, x: i32, y: i32, radius: i32, color: u32) {
    pintar_circulo(hdc, x, y, radius + 1, color, INK);
}

unsafe fn shape(hdc: HDC, points: &[POINT], color: u32) {
    let brush = CreateSolidBrush(color);
    let pen = CreatePen(PS_SOLID, 2, INK);
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);
    Polygon(hdc, points.as_ptr(), points.len() as i32);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    DeleteObject(pen);
    DeleteObject(brush);
}

unsafe fn stroke(hdc: HDC, points: &[POINT], color: u32, width: i32) {
    for (tint, weight) in [(INK, width + 2), (color, width)] {
        let pen = CreatePen(PS_SOLID, weight, tint);
        let old = SelectObject(hdc, pen);
        Polyline(hdc, points.as_ptr(), points.len() as i32);
        SelectObject(hdc, old);
        DeleteObject(pen);
    }
}

unsafe fn frame_box(hdc: HDC, rect: Caja, color: u32, width: i32, corners: bool) {
    let Caja { l, t, r, b } = rect;
    let width = width.min((rect.ancho().min(rect.alto()) / 3).max(1));
    if !corners {
        contorno(hdc, Caja::nueva(l - 1, t - 1, r + 1, b + 1), INK, width + 2);
        contorno(hdc, rect, color, width);
        return;
    }
    let dx = (rect.ancho() / 4).max(2);
    let dy = (rect.alto() / 5).max(2);
    for (x, sx) in [(l, 1), (r, -1)] {
        for (y, sy) in [(t, 1), (b, -1)] {
            stroke(
                hdc,
                &[
                    POINT { x: x + dx * sx, y },
                    POINT { x, y },
                    POINT { x, y: y + dy * sy },
                ],
                color,
                width,
            );
        }
    }
}

struct Label {
    bounds: Caja,
    text: String,
    color: u32,
    font: i32,
    opacity: u32,
    below: bool,
}

impl Label {
    fn new(bounds: Caja, text: String, color: u32) -> Self {
        Self {
            bounds,
            text,
            color,
            font: 13,
            opacity: 100,
            below: false,
        }
    }

    unsafe fn paint(&self, hdc: HDC, w: i32, h: i32, occupied: &mut Vec<Caja>) {
        let font = label_font(self.font);
        let old = SelectObject(hdc, font);
        let mut width = 0;
        let mut line_height = self.font;
        for line in self.text.lines() {
            let text = a_utf16(line);
            let mut extent = SIZE::default();
            GetTextExtentPoint32W(hdc, text.as_ptr(), (text.len() - 1) as i32, &mut extent);
            width = width.max(extent.cx);
            line_height = line_height.max(extent.cy);
        }
        SelectObject(hdc, old);
        let height = line_height * (self.text.lines().count() as i32) + 6;
        let bounds = place_label(self.bounds, width + 16, height, w, h, occupied, self.below);
        occupied.push(bounds);
        let background = rgb(24, 25, 33);
        if self.opacity == 100 {
            pintar_relleno(hdc, bounds, 5, background, INK, 1);
        } else {
            density(hdc, bounds, background, self.opacity);
        }
        let format = DT_CENTER | DT_END_ELLIPSIS;
        for (i, line) in self.text.lines().enumerate() {
            let top = bounds.t + 3 + i as i32 * line_height;
            if i != 0 && top + line_height > bounds.b {
                break;
            }
            let caption = Caja::nueva(
                bounds.l + 5,
                top,
                bounds.r - 5,
                (top + line_height).min(bounds.b),
            );
            if self.opacity < 100 {
                for (x, y) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    escribir(
                        hdc,
                        line,
                        Caja::nueva(caption.l + x, caption.t + y, caption.r + x, caption.b + y),
                        font,
                        INK,
                        format,
                    );
                }
            }
            let tint = if i == 0 {
                self.color
            } else {
                mezclar_ref(self.color, 0xffffff, 125)
            };
            escribir(hdc, line, caption, font, visible_color(tint), format);
        }
    }
}

fn place_label(
    anchor: Caja,
    width: i32,
    height: i32,
    w: i32,
    h: i32,
    occupied: &[Caja],
    prefer_below: bool,
) -> Caja {
    let width = width.min(w - 4);
    let height = height.min(h - 4);
    let x = ((anchor.l + anchor.r - width) / 2).clamp(2, w - width - 2);
    let above = anchor.t - height - 4;
    let below = anchor.b + 4;
    let mut best = None;
    for step in 0..4 {
        let mut candidates = [above - step * (height + 3), below + step * (height + 3)];
        if prefer_below {
            candidates.swap(0, 1);
        }
        for y in candidates {
            let y = y.clamp(2, h - height - 2);
            let rect = Caja::nueva(x, y, x + width, y + height);
            let overlap: i64 = occupied
                .iter()
                .map(|c| {
                    let dx = (rect.r.min(c.r) - rect.l.max(c.l)).max(0);
                    let dy = (rect.b.min(c.b) - rect.t.max(c.t)).max(0);
                    i64::from(dx) * i64::from(dy)
                })
                .sum();
            if overlap == 0 {
                return rect;
            }
            if best.is_none_or(|(score, _)| overlap < score) {
                best = Some((overlap, rect));
            }
        }
    }
    best.unwrap().1
}

struct Fonts([HFONT; 10]);
impl Drop for Fonts {
    fn drop(&mut self) {
        for font in self.0 {
            if !font.is_null() {
                unsafe {
                    DeleteObject(font);
                }
            }
        }
    }
}

fn label_font(size: i32) -> HFONT {
    thread_local! { static FONTS:RefCell<Fonts>=const { RefCell::new(Fonts([std::ptr::null_mut();10])) }; }
    FONTS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let slot = &mut cache.0[(size.clamp(11, 20) - 11) as usize];
        if slot.is_null() {
            *slot = unsafe { crear_fuente(size, FW_SEMIBOLD, "Segoe UI Semibold") };
        }
        *slot
    })
}

#[cfg(test)]
#[path = "visible_ipc_test.rs"]
mod ipc_test;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping_selection_is_explicit_and_resets_the_sequence_and_retry() {
        // Use a synthetic identifier separate from the publisher test in this process.
        let pid = std::process::id() | (1 << 31);
        let mut screen = Screen::default();
        let old = View::new(pid, Page::V4, true).unwrap();
        let legacy = format!(
            "{}\nstatus,0,0,0,0,ok\nplayer,5000,5000,400,800,Legacy,28\n",
            crate::bridge::epoch_ms()
        );
        assert!(old.write(legacy.as_bytes()));
        let now = Instant::now();
        assert!(screen.update_for_protocol(pid, VISUALS, now, false));
        assert!(screen.view.is_none() && screen.frame.is_empty());
        assert!(screen.update_for_protocol(pid, VISUALS, now, true));
        assert!(screen.frame.contains("Legacy"));
        assert_eq!(screen.status(), Some("ok"));
        let previous_seq = screen.last;
        assert!(screen.update_for_protocol(pid, VISUALS, now, false));
        assert!(screen.received.is_none() && screen.frame.is_empty());
        assert_eq!(screen.last, 0);
        assert_eq!(screen.status(), None);

        let current = View::new(pid, Page::V5, true).unwrap();
        let frame = format!(
            "{}\nstatus,0,0,0,0,ok\nitem,4000,3000,400,400,Apple,25,260|2\n",
            crate::bridge::epoch_ms()
        );
        assert!(current.write(frame.as_bytes()));
        assert!(!screen.update_for_protocol(pid, VISUALS, now, false));
        let later = now + Duration::from_millis(110);
        assert!(screen.update_for_protocol(pid, VISUALS, later, false));
        assert!(screen.frame.contains("Apple") && !screen.frame.contains("Legacy"));
        assert_eq!(screen.last, previous_seq);
        assert!(screen.update_for_protocol(pid, VISUALS, later, true));
        assert!(screen.frame.contains("Legacy") && !screen.frame.contains("Apple"));
        assert!(screen.update_for_protocol(pid, VISUALS, later + Duration::from_millis(310), true));
        assert!(screen.frame.is_empty() && screen.status().is_none());
        assert!(screen.update_for_protocol(pid, 0, later, true));
        assert!(screen.view.is_none());
        drop(old);
        assert!(screen.update_for_protocol(pid, VISUALS, later, true));
        assert!(screen.view.is_none() && screen.frame.is_empty());
    }

    #[test]
    fn each_mapping_validates_its_own_capacity_before_reading() {
        let pid = std::process::id() | (1 << 30);
        for (page, limit) in [(Page::V4, 4096usize), (Page::V5, 16384usize)] {
            let writer = View::new(pid, page, true).unwrap();
            let reader = View::new(pid, page, false).unwrap();
            assert_eq!(std::mem::size_of_val(reader.data()), limit + 8);
            assert!(!reader.write(b"read only"));
            assert!(!writer.write(&vec![b'x'; limit + 1]));
            assert!(writer.write(&vec![b'a'; limit]));
            assert_eq!(reader.read(0).unwrap().1.len(), limit);
            writer.data()[1].store((limit + 1) as u32, Relaxed);
            assert!(reader.read(0).is_none());
            assert!(writer.write(b"compact"));
            assert_eq!(reader.read(0).unwrap().1, "compact");
        }
    }

    #[test]
    fn shared_frames_expire_and_follow_the_active_game() {
        let pid = std::process::id();
        let now = Instant::now();
        let mut screen = Screen::default();
        let frame = format!(
            "{}\nplayer,5100,4000,200,450,test,38\nstatus,0,0,0,0,ok\n",
            crate::bridge::epoch_ms()
        );
        assert!(publish(frame.as_bytes()));
        assert!(screen.update(pid, VISUALS, now));
        assert!(screen.frame.contains("test"));
        assert_eq!(screen.status(), Some("ok"));
        assert!(!screen.update(pid, VISUALS, now));
        assert!(screen.update(pid, VISUALS, now + Duration::from_millis(310)));
        assert!(screen.frame.is_empty());
        assert_eq!(screen.status(), None);
        assert!(publish(frame.as_bytes()));
        assert!(screen.update(pid, VISUALS, now));
        assert!(screen.update(pid + 1, VISUALS, now));
        assert!(screen.frame.is_empty());
        assert_eq!(screen.status(), None);
        let mut large = format!("{}\nstatus,0,0,0,0,ok\n", crate::bridge::epoch_ms()).into_bytes();
        large.resize(LIMIT, b' ');
        assert!(publish(&large));
        assert!(screen.update(pid, VISUALS, Instant::now()));
        assert!(screen.frame.len() > 4096);
        assert_eq!(screen.status(), Some("ok"));
        assert!(publish(frame.as_bytes()));
        assert!(screen.update(pid, VISUALS, Instant::now()));
        assert_eq!(screen.frame, frame.split_once('\n').unwrap().1);
        assert!(!publish(&[1; LIMIT + 1]));
        assert!(parse("player,1,4,5,600,a").is_some());
        for row in [
            "player,1,4,5,99999999,",
            "item,1,1,1,1,b,c",
            "ping,-1,0,0,0,12",
        ] {
            assert!(parse(row).is_none());
        }
    }

    fn set(cfg: &mut Config, id: &'static str, key: &str, value: u32) {
        let opt = crate::visuales::opciones(id)
            .iter()
            .find(|o| o.clave == key)
            .unwrap();
        cfg.visuales.set(id, *opt, value);
    }

    #[test]
    fn only_explicitly_visible_names_can_be_expanded() {
        let row = parse("player,1,2,3,4,Alex,38,16|20|[Team] Alex|Sword+Helmet|Speed|1|1").unwrap();
        let Detail::Actor(actor) = row.detail else {
            panic!("missing actor")
        };
        let mut cfg = Config::default();
        let id = "name_tags";
        for key in ["display", "equipment", "health", "strength", "effects"] {
            set(&mut cfg, id, key, 1);
        }
        let label = row.name_tag(actor, &cfg, INK, Caja::default()).unwrap();
        assert_eq!(
            label.text,
            "[Team] Alex  16/20 HP  STR  3.8 m\nSword · Helmet\nSpeed"
        );
        let hidden = Row { label: "", ..row };
        assert!(hidden.name_tag(actor, &cfg, INK, Caja::default()).is_none());
        assert_eq!(hidden.name(actor, true), "");
        set(&mut cfg, "player_esp", "priority", 1);
        cfg.visuales
            .set_texto("player_esp", "names", "Alexandra, Steve");
        assert!(!row.player_allowed(actor, &cfg));
        cfg.visuales.set_texto("player_esp", "names", "Steve, alex");
        assert!(row.player_allowed(actor, &cfg));
        set(&mut cfg, "player_esp", "enemy", 1);
        assert!(!row.player_allowed(actor, &cfg));
        let partial = parse("animal,1,2,3,4,Cow,15,||Cow||||").unwrap();
        let Detail::Actor(cow) = partial.detail else {
            panic!("missing animal")
        };
        assert!(partial.name_tag(cow, &cfg, INK, Caja::default()).is_none());
        set(&mut cfg, id, "animals", 1);
        assert_eq!(
            partial
                .name_tag(cow, &cfg, INK, Caja::default())
                .unwrap()
                .text,
            "Cow  1.5 m"
        );
        assert!(parse("mob,1,2,3,4,Zombie,44,10|20|||||").is_some());
    }

    #[test]
    fn name_tag_groups_have_independent_fields_and_ranges() {
        let mut cfg = Config::default();
        let id = "name_tags";
        let player = parse("player,5000,5000,1200,200,Alex,80,16|20|Alex|Sword|Speed|0|1").unwrap();
        let mob = Row {
            kind: "mob",
            label: "Zombie",
            ..player
        };
        let animal = Row {
            kind: "animal",
            label: "Cow",
            ..player
        };
        let Detail::Actor(actor) = player.detail else {
            panic!("missing metadata")
        };
        let tag = |r: Row<'_>, cfg: &Config| {
            r.name_tag(actor, cfg, INK, Caja::default())
                .map(|label| label.text)
        };
        for key in [
            "animals",
            "mobs",
            "health",
            "effects",
            "equipment",
            "strength",
        ] {
            set(&mut cfg, id, key, 1);
        }
        set(&mut cfg, id, "range", 4);
        set(&mut cfg, id, "animal_range", 8);
        set(&mut cfg, id, "mob_range", 7);
        assert_eq!(tag(player, &cfg), None);
        assert_eq!(tag(mob, &cfg), None);
        assert_eq!(tag(animal, &cfg).as_deref(), Some("Cow  8.0 m"));
        set(&mut cfg, id, "mob_range", 8);
        set(&mut cfg, id, "mob_health", 1);
        set(&mut cfg, id, "mob_distance", 0);
        set(&mut cfg, id, "animal_effects", 1);
        assert_eq!(tag(mob, &cfg).as_deref(), Some("Zombie  16/20 HP"));
        assert_eq!(tag(animal, &cfg).as_deref(), Some("Cow  8.0 m\nSpeed"));
        set(&mut cfg, id, "animal_health", 1);
        set(&mut cfg, id, "animal_distance", 0);
        set(&mut cfg, id, "mob_effects", 1);
        set(&mut cfg, id, "range", 64);
        assert_eq!(tag(animal, &cfg).as_deref(), Some("Cow  16/20 HP\nSpeed"));
        assert_eq!(tag(mob, &cfg).as_deref(), Some("Zombie  16/20 HP\nSpeed"));
        assert_eq!(
            tag(player, &cfg).as_deref(),
            Some("Alex  16/20 HP  STR  8.0 m\nSword\nSpeed")
        );
        set(&mut cfg, id, "animals", 0);
        assert_eq!(tag(animal, &cfg), None);
        assert!(tag(mob, &cfg).is_some());
        set(&mut cfg, id, "mobs", 0);
        assert_eq!(tag(mob, &cfg), None);
    }

    #[test]
    fn option_previews_use_the_edited_type() {
        for (key, expected) in [
            ("mobs", "mob"),
            ("mob_range", "mob"),
            ("animals", "animal"),
            ("animal_health", "animal"),
            ("players", "player"),
            ("effects", "player"),
        ] {
            let sample = Screen::preview_for("name_tags", key);
            assert_eq!(parse(&sample.frame).unwrap().kind, expected);
            assert_eq!(sample.mask, modules::extension("name_tags"));
        }
        for kind in [
            "chest",
            "trapped",
            "ender",
            "hopper",
            "furnace",
            "dispenser",
            "dropper",
        ] {
            for key in [kind.to_owned(), format!("{kind}_color")] {
                let sample = Screen::preview_for("chest_esp", &key);
                assert!(
                    matches!(parse(&sample.frame).unwrap().detail,Detail::Storage{kind:actual,..} if actual==kind)
                );
            }
        }
        for kind in [
            "arrow",
            "pearl",
            "potion",
            "egg",
            "snowball",
            "fireball",
            "uncommon_color",
        ] {
            let wanted = if kind == "uncommon_color" {
                "potion"
            } else {
                kind
            };
            let sample = Screen::preview_for("indicators", kind);
            assert_eq!(
                parse(&sample.frame).unwrap().detail,
                Detail::Projectile {
                    kind: wanted,
                    level: 2
                }
            );
        }
        assert_eq!(
            Screen::preview_for("pointers", "radius").frame,
            Screen::preview("pointers").frame
        );
    }

    #[test]
    fn player_flags_are_optional_and_each_module_respects_its_filters() {
        let mut cfg = Config::default();
        let row = parse("player,1,2,3,4,Alex,30,12|20|Alex|||0|0|2").unwrap();
        let Detail::Actor(friend) = row.detail else {
            panic!("missing friend")
        };
        assert!(friend.friend() && !friend.bot());
        let id = "player_esp";
        set(&mut cfg, id, "priority", 1);
        assert!(row.player_allowed(friend, &cfg));
        set(&mut cfg, id, "listed", 1);
        assert!(!row.player_allowed(friend, &cfg));
        cfg.visuales.set_texto(id, "names", "Alex");
        assert!(row.player_allowed(friend, &cfg));
        set(&mut cfg, id, "enemy", 1);
        assert!(!row.player_allowed(friend, &cfg));
        let bot = Living { flags: 1, ..friend };
        set(&mut cfg, id, "hide_bots", 1);
        assert!(!row.player_allowed(bot, &cfg));
        set(&mut cfg, "name_tags", "hide_bots", 0);
        assert!(row.name_tag(bot, &cfg, INK, Caja::default()).is_some());
        set(&mut cfg, "name_tags", "hide_bots", 1);
        assert!(row.name_tag(bot, &cfg, INK, Caja::default()).is_none());
        assert!(parse("player,1,2,3,4,Alex,30,12|20|Alex|||0|0|3").is_some());
        assert!(parse("player,1,2,3,4,Alex,30,12|20|Alex|||0|0|4").is_none());
        assert!(parse("mob,1,2,3,4,Alex,30,12|20|Alex|||0|0|1").is_none());
        for module in ["name_tags", "item_esp"] {
            set(&mut cfg, module, "auto_scale", 1);
            let base = scaled_size(&cfg, module, None);
            let near = scaled_size(&cfg, module, Some(20));
            let far = scaled_size(&cfg, module, Some(600));
            assert!(base <= near && near < far && far <= 20);
        }
    }

    #[test]
    fn group_only_nearby_matching_items_inside_range() {
        let mut rows = [
            parse("item,5000,5000,200,200,Apple,40,260|4"),
            parse("item,5010,5050,200,200,Apple,43,260|3"),
            parse("item,8000,5000,200,200,Apple,41,260|1"),
            parse("item,5000,5000,200,200,Apple,121,260|2"),
            parse("item,5000,5000,200,200,Apple,51,260|5"),
            parse("item,5000,5000,200,200,Diamond,40,264|1"),
        ];
        group_items(&mut rows, 1280, 720, 5);
        assert_eq!(rows[0].unwrap().detail, Detail::Item { id: 260, count: 7 });
        assert!(rows[1].is_none());
        assert!(rows[2..].iter().all(Option::is_some));
        let mut cfg = Config::default();
        set(&mut cfg, "item_esp", "whitelist", 1);
        assert!(!rows[0].unwrap().item_allowed(&cfg));
        cfg.visuales.set_texto("item_esp", "allowed", "264, apple");
        assert!(rows[0].unwrap().item_allowed(&cfg));
        assert!(rows[5].unwrap().item_allowed(&cfg));
    }

    #[test]
    fn extended_fields_are_typed_and_bounded() {
        assert_eq!(
            parse("chest,1,2,3,4,Trapped,40,trapped|1").unwrap().detail,
            Detail::Storage {
                kind: "trapped",
                open: true
            }
        );
        assert_eq!(
            parse("projectile,1,2,3,4,Incoming,40,arrow|2")
                .unwrap()
                .detail,
            Detail::Projectile {
                kind: "arrow",
                level: 2
            }
        );
        for invalid in [
            "item,1,2,3,4,Apple,40,260|0",
            "chest,1,2,3,4,Trap,40,other|1",
            "chest,1,2,3,4,Chest,40,chest|2",
            "projectile,1,2,3,4,Visible,40,arrow|3",
            "player,1,2,3,4,Alex,41,16|20|Name|||0|1|extra",
            "player,1,2,3,4,Alex,41,16|20|Name|||0|1,extra",
            "player,1,2,3,4,Alex,41,16|20|Name\t|||0|1",
            "block,1,2,3,4,Stone,52,54|1",
        ] {
            assert!(parse(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn optional_distances_are_separate_from_the_label() {
        for kind in ["player", "item", "projectile", "block", "chest"] {
            let line = format!("{kind},5000,4600,200,400,Sample,42");
            let row = parse(&line).unwrap();
            assert_eq!(row.text(true), "Sample  4.2 m");
            assert_eq!(row.text(false), "Sample");
            assert!(!in_range(row.distance, || 4));
            assert!(in_range(row.distance, || 5));
        }
        let legacy = parse("block,1200,3400,800,800,Stone  3.2 m").unwrap();
        assert_eq!(legacy.text(false), "Stone");
        assert_eq!(legacy.text(true), "Stone  3.2 m");
        assert!(in_range(legacy.distance, || panic!(
            "legacy row has no range"
        )));
        assert!(in_range(Some(640), || 64));
        for line in [
            "point,1,1,0,0,0,10",
            "item,1,1,1,1,b,-1",
            "player,1,1,1,1,b,1.1",
            "player,1,1,1,1,b,42,extra",
            "status,0,0,0,0,ok,1",
            "item,0,0,0,0,apple,",
        ] {
            assert!(parse(line).is_none(), "{line}");
        }
    }

    #[test]
    fn status_after_notice_and_48_markers_and_compact_labels() {
        let markers = "point,1,2,0,0,0\n".repeat(48);
        let frame = format!("notice,0,0,0,0,test\n{markers}status,0,0,0,0,projection\n");
        assert_eq!(Screen::sample(&frame).status(), Some("projection"));
        assert_eq!(Screen::sample(&markers).status(), None);
        let anchor = Caja::nueva(110, 80, 160, 140);
        let first = place_label(anchor, 120, 23, 250, 200, &[], false);
        let second = place_label(anchor, 120, 23, 250, 200, &[first], false);
        assert!(!first.solapa(second));
        let small = place_label(anchor, 180, 32, 60, 25, &[], false);
        assert!(small.l >= 0 && small.r <= 60 && small.t >= 0 && small.b <= 25);
        assert_ne!(visible_color(rgb(255, 0, 255)), rgb(255, 0, 255));
    }

    #[test]
    fn every_marker_preview_paints_without_a_game_or_bridge() {
        use std::ptr::null_mut;
        use windows_sys::Win32::Graphics::Gdi::{
            CreateCompatibleDC, CreateDIBSection, DeleteDC, GdiFlush, BITMAPINFO, BITMAPINFOHEADER,
            BI_RGB, DIB_RGB_COLORS,
        };
        let (w, h) = (180, 68);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let cfg = Config::default();
        let palette = tema(cfg.acento);
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let mut data = null_mut();
            let image = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
            assert!(!image.is_null());
            let old = SelectObject(dc, image);
            let count = (w * h) as usize;
            std::ptr::write_bytes(data.cast::<u32>(), 0, count);
            density(dc, Caja::nueva(0, 0, 8, 8), rgb(255, 0, 0), 25);
            GdiFlush();
            let pixels = std::slice::from_raw_parts(data.cast::<u32>(), count);
            assert_eq!(
                pixels.iter().filter(|&&p| p & 0xffffff == 0xff0000).count(),
                16
            );
            assert_eq!(pixels.iter().filter(|&&p| p != 0).count(), 16);
            let mut samples = Vec::<Vec<u32>>::new();
            for style in 0..5 {
                std::ptr::write_bytes(data.cast::<u32>(), 0, count);
                actor_frame(dc, Caja::nueva(60, 8, 92, 62), palette.acento, 2, style);
                GdiFlush();
                let pixels = std::slice::from_raw_parts(data.cast::<u32>(), count);
                assert!(pixels.iter().any(|&v| v != 0));
                assert!(!samples.iter().any(|earlier| earlier == pixels));
                samples.push(pixels.to_vec());
            }
            for &id in modules::EXTENSIONES
                .iter()
                .filter(|&&id| modules::extension(id) & VISUALS != 0)
            {
                let example = Screen::preview(id);
                assert_eq!(example.mask, modules::extension(id));
                std::ptr::write_bytes(data.cast::<u32>(), 0, count);
                example.draw(dc, w, h, &palette, &cfg);
                GdiFlush();
                let pixels = std::slice::from_raw_parts(data.cast::<u32>(), count);
                assert!(
                    pixels.iter().filter(|&&px| px != 0).count() > 10,
                    "empty preview for {id}"
                );
            }
            // Agent protocol 5 (HUD v4) publishes six- or seven-field samples.
            // Repainting a row with an unrelated permission must produce no pixels.
            for (id, row) in [
                ("player_esp", "player,5000,5000,1000,3000,Alex,25"),
                ("pointers", "player,5000,5000,1000,3000,,25"),
                ("name_tags", "player,5000,5000,1000,3000,Alex"),
                ("item_esp", "item,5000,5000,1000,3000,Apple,25"),
                ("block_esp", "block,5000,5000,1000,3000,Stone  2.5 m"),
                ("chest_esp", "chest,5000,5000,1000,3000,Chest,25"),
                ("indicators", "projectile,5000,5000,200,200,Incoming,25"),
                ("trajectories", "point,5000,5000,0,0,0"),
                ("ping_fix", "ping,0,0,0,0,52"),
            ] {
                let mut legacy = Screen::sample(row);
                legacy.page = Page::V4;
                for authorized in [false, true] {
                    legacy.mask = modules::extension(if authorized { id } else { "friends" });
                    std::ptr::write_bytes(data.cast::<u32>(), 0, count);
                    legacy.draw(dc, w, h, &palette, &cfg);
                    GdiFlush();
                    let pixels = std::slice::from_raw_parts(data.cast::<u32>(), count);
                    assert_eq!(pixels.iter().any(|&px| px != 0), authorized, "{id}");
                }
            }
            let mut hidden = Screen::sample("player,5000,5000,1000,3000,,25");
            hidden.mask = modules::extension("name_tags");
            std::ptr::write_bytes(data.cast::<u32>(), 0, count);
            hidden.draw(dc, w, h, &palette, &cfg);
            GdiFlush();
            assert!(std::slice::from_raw_parts(data.cast::<u32>(), count)
                .iter()
                .all(|&px| px == 0));
            SelectObject(dc, old);
            DeleteObject(image);
            DeleteDC(dc);
        }
    }
}
