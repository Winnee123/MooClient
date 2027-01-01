//! One frame of visible HUD annotations, local to this Windows session.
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
        Polyline, RestoreDC, RoundRect, SaveDC, SelectObject, SetBkColor, SetBkMode,
        SetDCBrushColor, SetDCPenColor, SetTextColor, TextOutW, DC_BRUSH, DC_PEN, DT_CENTER,
        DT_END_ELLIPSIS, FW_SEMIBOLD, HDC, HFONT, NULL_BRUSH, PS_SOLID, TRANSPARENT,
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
const SILVER: u32 = rgb(178, 195, 216);
const LIGHT: u32 = rgb(239, 245, 255);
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
    preview: bool,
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

    /// Debug reports the current frame before range, name and style filters.
    /// Only fixed state names and aggregate counts can reach the overlay.
    pub(crate) fn resumen(&self) -> String {
        if self.mask & VISUALS == 0 {
            return "visuals off".to_owned();
        }
        let state = match self.status() {
            None => return "no signal".to_owned(),
            Some(
                s @ ("ok" | "camera" | "projection" | "entities" | "blocks" | "path" | "ping"),
            ) => s,
            Some(_) => "unknown",
        };
        let (mut players, mut blocks, mut other) = (0, 0, 0);
        for row in self.frame.lines().take(MAX_ROWS).filter_map(parse) {
            match row.kind {
                "player" => players += 1,
                "block" => blocks += 1,
                "item" | "mob" | "animal" | "chest" | "projectile" | "point" => other += 1,
                _ => {}
            }
        }
        if state == "ok" && players + blocks + other == 0 {
            "ok · empty scene".to_owned()
        } else {
            format!("{state} · players {players} · blocks {blocks} · other {other}")
        }
    }

    fn ping_caption(&self, rows: &[Option<Row<'_>>]) -> Option<String> {
        if self.mask & modules::extension("ping_fix") == 0
            || self.received.is_some_and(|ts| ts.elapsed() > MAX_AGE)
        {
            return None;
        }
        // No tab-list entry is common immediately after joining. A fresh
        // status record distinguishes that case from an absent publisher.
        let mut status = false;
        let mut ping = None;
        let mut repeated = false;
        for row in rows.iter().flatten().filter(|row| row.dims == [0; 4]) {
            match row.kind {
                "status" if !row.label.is_empty() => status = true,
                "ping" => repeated |= ping.replace(row.label).is_some(),
                _ => {}
            }
        }
        if let Some(ms) = ping
            .and_then(number)
            .filter(|ms| !repeated && *ms <= i32::MAX as u32)
        {
            return Some(format!("{ms} ms"));
        }
        status.then(|| "ping —".to_owned())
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
            preview: true,
            ..Self::default()
        }
    }

    pub(crate) fn preview_for(id: &str, key: &str) -> Self {
        // The same type and switches as in a live frame, without reading the game.
        let kind = key.strip_suffix("_color").unwrap_or(key);
        let frame = match id {
            // Vary one property of the synthetic scene so toggling filters
            // and grouping is observable without changing any live permissions.
            "player_esp" if key == "enemy" => {
                "player,5000,5900,1600,5850,Alex,36,14|20|[Blue] Alex|||1|0".to_owned()
            }
            "player_esp" | "name_tags" if key == "hide_bots" => {
                "player,5000,5900,1600,5850,Alex,36,14|20|[Blue] Alex|||0|0|1".to_owned()
            }
            "player_esp" | "name_tags" if key == "range" => {
                "player,5000,5900,1600,5850,Alex,120,14|20|[Blue] Alex|||0|0".to_owned()
            }
            "name_tags" if key == "animal_range" => {
                "animal,5000,8800,1200,200,Cow,120,8|10|Cow||Speed||".to_owned()
            }
            "name_tags" if key == "mob_range" => {
                "mob,5000,8800,1200,200,Zombie,120,14|20|Zombie||Weakness||".to_owned()
            }
            "name_tags" if key == "animals" || key.starts_with("animal_") => {
                "animal,5000,8800,1200,200,Cow,36,8|10|Cow||Speed||".to_owned()
            }
            "name_tags" if key == "mobs" || key.starts_with("mob_") => {
                "mob,5000,8800,1200,200,Zombie,36,14|20|Zombie||Weakness||".to_owned()
            }
            "item_esp" if key == "group" => concat!(
                "item,4650,6500,800,1800,Apple,24,260|2\n",
                "item,5350,6500,800,1800,Apple,26,260|3"
            )
            .to_owned(),
            "item_esp" if matches!(key, "range" | "auto_scale") => {
                "item,5000,6500,1250,3000,Apple,120,260|3".to_owned()
            }
            "pointers" if matches!(key, "range" | "fade") => {
                "player,5000,2700,700,300,Alex,240".to_owned()
            }
            "block_esp" if key == "range" => "block,5000,6500,1650,4200,Stone,35".to_owned(),
            "chest_esp" if key == "range" => {
                "chest,5000,6500,2000,3700,Chest,120,chest|1".to_owned()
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
            "indicators" if key == "mode" => concat!(
                "projectile,1800,7000,0,0,Visible,33,arrow|0\n",
                "projectile,5000,6200,0,0,Incoming,33,arrow|1\n",
                "projectile,8200,7000,0,0,Impact,33,arrow|2"
            )
            .to_owned(),
            "indicators" if key == "range" => {
                "projectile,5000,8300,0,0,Arrow,120,arrow|2".to_owned()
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
            preview: true,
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
        if w < 32
            || h < 24
            || self.frame.is_empty()
            || self.mask == 0
            || self.received.is_some_and(|ts| ts.elapsed() > MAX_AGE)
        {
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
        let mut layout = LabelLayout::new(w, h);
        let mut previous = None;
        let mut endpoints = Vec::new();
        let mut rows: Vec<_> = self.frame.lines().take(MAX_ROWS).map(parse).collect();
        if let Some(caption) = self.ping_caption(&rows) {
            let id = "ping_fix";
            let x = match settings.get(id, "position") {
                1 => w / 2,
                2 => 10,
                _ => w - 10,
            };
            let mut label = Label::new(Caja::nueva(x, h - 6, x, h - 6), caption, color(id));
            label.font = size(id, "size", 11, 20);
            label.opacity = if settings.on(id, "background") {
                100
            } else {
                0
            };
            label.ping = true;
            label.secondary = label.text.strip_suffix(" ms").map(str::len);
            labels.push(label);
        }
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
            let bounds = fit_marker(Caja::nueva(x - dx, y - dy, x + dx, y + dy), w, h);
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
                            fit_marker(expand(bounds, 3), w, h)
                        };
                        if settings.on(id, "box") || settings.get(id, "fill") > 0 {
                            layout.markers.push(frame);
                        }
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
                            layout.markers.push(health_bar(hdc, frame, actor, w));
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
                        let r = size(id, "size", 3, 12).min(h / 2 - 2);
                        let offset = (r + 5) * size(id, "radius", 25, 200) / 100;
                        let x = x.clamp(r + 2, w - r - 2);
                        let y = (bounds.b + offset).clamp(r + 2, h - r - 2);
                        let pointer = Caja::nueva(x - r, y - r, x + r, y + r);
                        layout.markers.push(pointer);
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
                            let mut tag =
                                Label::new(pointer, distance_text("", row.distance), tint);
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
                    let style = settings.get(id, "style");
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
                        "block" if style == 1 => {
                            // Label-only mode must not retain the previous
                            // block fill and tracer over the crosshair.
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
                    if style != 1 {
                        layout.markers.push(bounds);
                        frame_box(hdc, bounds, tint, size(id, "width", 1, 4), false);
                        if highlight {
                            dot(
                                hdc,
                                bounds.r.min(w - 6),
                                bounds.t.max(6),
                                4,
                                rgb(250, 247, 211),
                            );
                        }
                    }
                    if style != 2 && !label.is_empty() {
                        let primary = label.len();
                        if settings.on(id, "distance") {
                            label = if row.distance.is_none() {
                                row.text(true)
                            } else {
                                distance_text(&label, row.distance)
                            };
                        }
                        let mut tag = Label::new(bounds, label, tint);
                        if tag.text.len() > primary {
                            tag.secondary = Some(primary);
                        }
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
                        // A later segment starts at the same pixel as the
                        // launch point. Paint both endpoint colors last.
                        endpoints.push((
                            x,
                            y,
                            radius + 2,
                            visible_color(settings.color_for(id, key, tema.acento)),
                        ));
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
                    let r = size(id, "size", 3, 12).min(h / 2 - 2);
                    let x = x.clamp(r + 2, w - r - 2);
                    let y =
                        (y - (r + 4) * size(id, "radius", 25, 200) / 100).clamp(r + 2, h - r - 2);
                    let indicator = Caja::nueva(x - r, y - r, x + r, y + r);
                    layout.markers.push(indicator);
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
                        let mut tag = Label::new(indicator, label, tint);
                        if !base.is_empty() && tag.text.len() > base.len() {
                            tag.secondary = Some(base.len());
                        }
                        labels.push(tag);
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
        for (x, y, radius, tint) in endpoints {
            dot(hdc, x, y, radius, tint);
        }
        if self.preview
            && labels.is_empty()
            && layout.markers.is_empty()
            && self.mask != modules::extension("trajectories")
        {
            escribir(
                hdc,
                "Sample hidden by settings",
                Caja::nueva(4, 0, w - 4, h),
                label_font(12),
                SILVER,
                DT_CENTER | DT_END_ELLIPSIS,
            );
        }
        if !labels.is_empty() {
            if self.pid != 0 {
                let occupied = &mut layout.occupied;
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
                label.paint(hdc, &mut layout);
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
        let mut hp = None;
        if s.on(id, health) && actor.maximum > 0 {
            let start = caption.len();
            caption.push_str(&format!("  {}/{} HP", actor.hp, actor.maximum));
            hp = Some((start, caption.len(), health_color(actor)));
        }
        if player && s.on(id, "strength") && actor.strength {
            caption.push_str("  STR");
        }
        let secondary = (s.on(id, distance) && self.distance.is_some()).then_some(caption.len());
        if secondary.is_some() {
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
        result.health = hp;
        result.secondary = secondary;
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

// Keep the entire outline visible, including tiny markers whose minimum
// on-screen size would otherwise push one of their edges off the viewport.
fn fit_marker(rect: Caja, w: i32, h: i32) -> Caja {
    let axis = |start: i32, end: i32, limit: i32| {
        let start = start.clamp(2, limit - 10);
        (start, end.clamp(start + 8, limit - 2))
    };
    let (l, r) = axis(rect.l, rect.r, w);
    let (t, b) = axis(rect.t, rect.b, h);
    Caja::nueva(l, t, r, b)
}

unsafe fn solid(hdc: HDC, rect: Caja, color: u32) {
    let old = SetDCBrushColor(hdc, visible_color(color));
    FillRect(hdc, &rect.rect(), GetStockObject(DC_BRUSH));
    SetDCBrushColor(hdc, old);
}

// The color-keyed window has no per-pixel alpha. Confine the shading
// to the existing label footprint and keep its surrounding pixels clear.
unsafe fn label_surface(hdc: HDC, bounds: Caja, accent: u32) {
    let Caja { l, t, r, b } = bounds;
    let upper = mezclar_ref(rgb(36, 43, 57), accent, 14);
    let lower = rgb(15, 18, 27);
    let brush = SelectObject(hdc, GetStockObject(DC_BRUSH));
    let pen = SelectObject(hdc, GetStockObject(DC_PEN));
    let old_pen = SetDCPenColor(hdc, rgb(7, 10, 17));
    let old_brush = SetDCBrushColor(hdc, rgb(24, 30, 42));
    RoundRect(hdc, l, t, r, b, 10, 10);
    SetDCBrushColor(hdc, old_brush);
    SetDCPenColor(hdc, old_pen);
    SelectObject(hdc, pen);
    SelectObject(hdc, brush);
    degradado(hdc, Caja::nueva(l + 2, t + 2, r - 2, b - 2), upper, lower);
    solid(
        hdc,
        Caja::nueva(l + 4, t + 1, r - 4, t + 2),
        mezclar_ref(upper, LIGHT, 46),
    );
    solid(
        hdc,
        Caja::nueva(l + 4, b - 2, r - 4, b - 1),
        rgb(10, 13, 21),
    );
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

fn health_color(actor: Living<'_>) -> u32 {
    let fraction = actor.hp.min(actor.maximum) as f64 / actor.maximum.max(1) as f64;
    mezclar_ref(
        rgb(249, 80, 85),
        rgb(91, 237, 144),
        (fraction * 255.0) as u8,
    )
}

unsafe fn health_bar(hdc: HDC, bounds: Caja, actor: Living<'_>, w: i32) -> Caja {
    let fraction = actor.hp.min(actor.maximum) as f64 / actor.maximum as f64;
    let height = (fraction * f64::from(bounds.alto())).round() as i32;
    let x = if bounds.l >= 7 {
        bounds.l - 6
    } else if bounds.r + 7 <= w {
        bounds.r + 3
    } else {
        // Both outer edges are clipped by a close-up, so inset the strip.
        bounds.l + 5
    };
    let strip = Caja::nueva(x - 1, bounds.t - 1, x + 4, bounds.b + 1);
    solid(hdc, strip, INK);
    if height > 0 {
        let tint = health_color(actor);
        let top = bounds.b - height;
        solid(hdc, Caja::nueva(x, top, x + 3, bounds.b), tint);
        solid(
            hdc,
            Caja::nueva(x, top, x + 1, bounds.b),
            mezclar_ref(tint, LIGHT, 62),
        );
        solid(
            hdc,
            Caja::nueva(x + 2, top, x + 3, bounds.b),
            mezclar_ref(tint, INK, 72),
        );
    }
    strip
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
    if radius >= 4 {
        let y = y - radius / 2;
        solid(
            hdc,
            Caja::nueva(x - radius / 2, y, x + 1, y + 1),
            mezclar_ref(color, LIGHT, 132),
        );
    }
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
        if width >= 2 {
            solid(
                hdc,
                Caja::nueva(l, t, r, t + 1),
                mezclar_ref(color, LIGHT, 78),
            );
            solid(
                hdc,
                Caja::nueva(l, b - 1, r, b),
                mezclar_ref(color, INK, 62),
            );
        }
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
    // Byte offsets recorded when composing the caption. Never infer
    // health or distance by parsing the displayed name.
    health: Option<(usize, usize, u32)>,
    secondary: Option<usize>,
    ping: bool,
}

fn caption_color(tint: u32) -> u32 {
    // Preserve the user's exact swatch on frames. Lift only dark text
    // that would disappear against the graphite backing and outline.
    let brightness = ((tint & 255) * 54 + ((tint >> 8) & 255) * 183 + (tint >> 16) * 19) >> 8;
    let lift = 142u32.saturating_sub(brightness);
    visible_color(mezclar_ref(tint, LIGHT, lift as u8))
}

struct CaptionLine<'a> {
    text: &'a str,
    glyphs: Vec<u16>,
    font: HFONT,
    extent: SIZE,
}

impl<'a> CaptionLine<'a> {
    unsafe fn measure(hdc: HDC, text: &'a str, font: HFONT) -> Self {
        let glyphs: Vec<_> = text.encode_utf16().collect();
        let mut extent = SIZE::default();
        let old = SelectObject(hdc, font);
        GetTextExtentPoint32W(hdc, glyphs.as_ptr(), glyphs.len() as i32, &mut extent);
        SelectObject(hdc, old);
        Self {
            text,
            glyphs,
            font,
            extent,
        }
    }

    unsafe fn paint(&self, hdc: HDC, rect: Caja, runs: [(usize, u32); 4], outline: bool) {
        let fits = self.extent.cx <= rect.ancho() && self.extent.cy <= rect.alto();
        let x = rect.l + (rect.ancho() - self.extent.cx) / 2;
        let y = rect.t + (rect.alto() - self.extent.cy) / 2;
        let old = SelectObject(hdc, self.font);
        let whole = |dx, dy, color| {
            if fits {
                SetTextColor(hdc, color);
                TextOutW(
                    hdc,
                    x + dx,
                    y + dy,
                    self.glyphs.as_ptr(),
                    self.glyphs.len() as i32,
                );
            } else {
                escribir(
                    hdc,
                    self.text,
                    Caja::nueva(rect.l + dx, rect.t + dy, rect.r + dx, rect.b + dy),
                    self.font,
                    color,
                    DT_CENTER | DT_END_ELLIPSIS,
                );
            }
        };
        if outline {
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                whole(dx, dy, INK);
            }
        }
        if !fits || runs[3].0 == 0 {
            whole(0, 0, runs[0].1);
        } else {
            // Draw each span from the original line's measured origin.
            // This preserves spaces, kerning and centering across colors.
            let mut start = 0;
            let mut left = x;
            for (i, &(_, color)) in runs.iter().enumerate() {
                let end = runs.get(i + 1).map_or(self.glyphs.len(), |&(bytes, _)| {
                    self.text[..bytes].encode_utf16().count()
                });
                if end <= start {
                    continue;
                }
                SetTextColor(hdc, color);
                TextOutW(
                    hdc,
                    left,
                    y,
                    self.glyphs[start..end].as_ptr(),
                    (end - start) as i32,
                );
                if end < self.glyphs.len() {
                    let mut prefix = SIZE::default();
                    GetTextExtentPoint32W(hdc, self.glyphs.as_ptr(), end as i32, &mut prefix);
                    left = x + prefix.cx;
                }
                start = end;
            }
        }
        SelectObject(hdc, old);
    }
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
            health: None,
            secondary: None,
            ping: false,
        }
    }

    fn runs(&self) -> [(usize, u32); 4] {
        let color = caption_color(self.color);
        let (start, end, health) = self.health.unwrap_or((0, 0, color));
        let secondary = self.secondary.map_or((end, color), |from| (from, SILVER));
        [(0, color), (start, health), (end, color), secondary]
    }

    unsafe fn paint(&self, hdc: HDC, layout: &mut LabelLayout) {
        if self.text.is_empty() {
            return;
        }
        let mut source = self.text.lines();
        let lines: [Option<CaptionLine>; 3] = std::array::from_fn(|i| {
            let size = if i == 0 {
                self.font
            } else {
                (self.font - 1).max(11)
            };
            source
                .next()
                .map(|text| CaptionLine::measure(hdc, text, label_font(size)))
        });
        let mut count = lines.iter().flatten().count();
        let icon = if self.ping { self.font + 5 } else { 0 };
        // A narrow preview or dense scene may only fit the main caption.
        // Drop whole optional lines before ever writing over another label.
        let (bounds, content_height) = loop {
            let kept = lines[..count].iter().flatten();
            let height: i32 = kept.clone().map(|l| l.extent.cy).sum();
            let width = kept.map(|l| l.extent.cx).max().unwrap_or(0);
            if height + 8 <= layout.h - 4 || count == 1 {
                if let Some(rect) =
                    layout.place(self.bounds, width + 16 + icon, height + 8, self.below)
                {
                    break (rect, height);
                }
            }
            count -= 1;
            if count == 0 {
                return;
            }
        };
        layout.occupied.push(expand(bounds, 1));
        if self.opacity == 100 {
            label_surface(hdc, bounds, self.color);
        } else {
            density(hdc, bounds, rgb(21, 26, 38), self.opacity);
        }
        let mut inset = 0;
        if self.ping && bounds.ancho() >= icon + 42 {
            let x = bounds.l + 8 + self.font / 2;
            let y = (bounds.t + bounds.b) / 2;
            let k = self.font / 2;
            stroke(
                hdc,
                &[
                    pt(x - k, y),
                    pt(x - k / 2, y),
                    pt(x - 1, y - k + 2),
                    pt(x + 1, y + k - 2),
                    pt(x + k / 2, y),
                    pt(x + k, y),
                ],
                caption_color(self.color),
                1,
            );
            inset = icon;
        }
        let mut top = bounds.t + ((bounds.alto() - content_height) / 2).max(0);
        for (i, line) in lines[..count].iter().flatten().enumerate() {
            let next = (top + line.extent.cy).min(bounds.b);
            let rect = Caja::nueva(bounds.l + 5 + inset, top, bounds.r - 5, next);
            let tones = if i == 0 {
                self.runs()
            } else {
                [(0, SILVER); 4]
            };
            line.paint(hdc, rect, tones, self.opacity < 100);
            top = next;
        }
    }
}

struct LabelLayout {
    w: i32,
    h: i32,
    occupied: Vec<Caja>,
    markers: Vec<Caja>,
}

impl LabelLayout {
    fn new(w: i32, h: i32) -> Self {
        Self {
            w,
            h,
            occupied: Vec::new(),
            markers: Vec::new(),
        }
    }

    fn place(&self, anchor: Caja, width: i32, height: i32, prefer_below: bool) -> Option<Caja> {
        let width = width.min(self.w - 4);
        let height = height.min(self.h - 4);
        let center = (anchor.l + anchor.r - width) / 2;
        if anchor.ancho() == 0 && anchor.alto() == 0 {
            // Fixed HUD text stays in its selected column. Move above tall
            // widgets such as Keystrokes instead of drifting to another side.
            let x = center.clamp(2, self.w - width - 2);
            let mut y = (anchor.t - height - 4).clamp(2, self.h - height - 2);
            while y >= 2 {
                let rect = Caja::nueva(x, y, x + width, y + height);
                let top = self
                    .occupied
                    .iter()
                    .filter(|c| rect.solapa(**c))
                    .map(|c| c.t)
                    .min();
                match top {
                    Some(top) => y = top - height - 3,
                    None => return Some(rect),
                }
            }
        }
        let middle = (anchor.t + anchor.b - height) / 2;
        let left = anchor.l - width - 4;
        let right = anchor.r + 4;
        let mut best = None;
        // Labels and fixed HUD widgets must stay readable. Prefer empty
        // space around visible markers, then the least covered area if a
        // close-up fills the screen. Never search beyond the local cluster.
        for step in 0..4 {
            let delta = step * (height + 3);
            let mut above = anchor.t - height - 4 - delta;
            let mut below = anchor.b + 4 + delta;
            if prefer_below {
                std::mem::swap(&mut above, &mut below);
            }
            for (x, y) in [
                (center, above),
                (center, below),
                (left, middle - delta),
                (right, middle - delta),
                (left, middle + delta),
                (right, middle + delta),
            ] {
                let x = x.clamp(2, self.w - width - 2);
                let y = y.clamp(2, self.h - height - 2);
                let rect = Caja::nueva(x, y, x + width, y + height);
                if self.occupied.iter().any(|c| rect.solapa(*c)) {
                    continue;
                }
                let overlap = |c: Caja| {
                    let dx = (rect.r.min(c.r) - rect.l.max(c.l)).max(0);
                    let dy = (rect.b.min(c.b) - rect.t.max(c.t)).max(0);
                    i64::from(dx) * i64::from(dy)
                };
                let score =
                    overlap(anchor) + self.markers.iter().copied().map(overlap).sum::<i64>();
                if score == 0 {
                    return Some(rect);
                }
                if best.is_none_or(|(lowest, _)| score < lowest) {
                    best = Some((score, rect));
                }
            }
        }
        best.map(|(_, rect)| rect)
    }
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
        let [(start, _), (hp, tone), (strength, _), (distance, muted)] = label.runs();
        assert_eq!(&label.text[start..hp], "[Team] Alex");
        assert_eq!(&label.text[hp..strength], "  16/20 HP");
        assert_eq!(&label.text[strength..distance], "  STR");
        assert_eq!(label.text[distance..].lines().next(), Some("  3.8 m"));
        assert_eq!(tone, health_color(actor));
        assert_eq!(muted, SILVER);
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
    fn summary_distinguishes_empty_off_and_stale_without_reporting_labels() {
        assert_eq!(Screen::default().resumen(), "visuals off");
        assert_eq!(Screen::sample("").resumen(), "no signal");
        let mut screen = Screen::sample("status,0,0,0,0,ok\nping,0,0,0,0,75\n");
        assert_eq!(screen.resumen(), "ok · empty scene");
        screen.frame.push_str(concat!(
            "player,3919,5800,792,4411,SamplePlayer,23,18|20|Display Sample Name|Helmet+Armor+Boots||0|\n",
            "player,10001,1,1,1,Invalid\nblock,1,2,3,4,Stone\n",
            "item,2,3,4,5,Sample Item\npoint,0,0,0,0,aim\nnotice,0,0,0,0,Private\n",
        ));
        assert_eq!(screen.resumen(), "ok · players 1 · blocks 1 · other 2");
        screen.frame = "status,0,0,0,0,Private text\n".into();
        assert_eq!(screen.resumen(), "unknown · players 0 · blocks 0 · other 0");
        screen.frame = "status,0,0,0,0,projection\n".into();
        assert_eq!(
            screen.resumen(),
            "projection · players 0 · blocks 0 · other 0"
        );
        screen.received = Some(Instant::now() - Duration::from_secs(1));
        assert_eq!(screen.resumen(), "no signal");
        screen.mask = modules::extension("friends");
        assert_eq!(screen.resumen(), "visuals off");
    }

    #[test]
    fn ping_placeholder_requires_a_fresh_frame_and_the_enabled_module() {
        let caption = |screen: &Screen| {
            let rows: Vec<_> = screen.frame.lines().take(MAX_ROWS).map(parse).collect();
            screen.ping_caption(&rows)
        };
        for page in [Page::V4, Page::V5] {
            let mut screen = Screen::sample("status,0,0,0,0,ok\n");
            screen.page = page;
            assert_eq!(caption(&screen).as_deref(), Some("ping —"));
            for malformed in ["-1", "+17", "", "2147483648", "10.0"] {
                screen.frame = format!("status,0,0,0,0,ping\nping,0,0,0,0,{malformed}\n");
                assert_eq!(caption(&screen).as_deref(), Some("ping —"));
            }
            screen.frame = "status,0,0,0,0,ok\nping,0,0,0,0,43\nping,0,0,0,0,14\n".into();
            assert_eq!(caption(&screen).as_deref(), Some("ping —"));
            screen.frame = "status,0,0,0,0,ok\nping,0,0,0,0,0\n".into();
            assert_eq!(caption(&screen).as_deref(), Some("0 ms"));
            screen.frame = "ping,0,0,0,0,42\n".into();
            assert_eq!(caption(&screen).as_deref(), Some("42 ms"));
            screen.frame = "status,0,1,0,0,ok\nping,0,4,0,0,22\n".into();
            assert!(caption(&screen).is_none());
            screen.frame = "status,0,0,0,0,ok\n".into();
            screen.mask = modules::extension("player_esp");
            assert!(caption(&screen).is_none());
            screen.mask = modules::extension("ping_fix");
            screen.received = Some(Instant::now() - Duration::from_secs(1));
            assert!(caption(&screen).is_none());
        }
        let mut layout = LabelLayout::new(854, 480);
        layout.occupied.push(Caja::nueva(10, 325, 180, 470));
        let left = layout
            .place(Caja::nueva(10, 474, 10, 474), 72, 21, false)
            .unwrap();
        assert_eq!(left.l, 2);
        assert!(left.b < 325);
    }

    #[test]
    fn player_rows_accept_optional_fields_even_without_a_visible_name() {
        // No renderer-approved name, but valid visible bounds and filtering bits.
        for sample in [
            "player,4250,5011,1500,4990,,33",
            "player,4250,5011,1500,4990,,33,|||||||0",
            "player,4250,5011,1500,4990,Alex,33,20|20|Alex||||",
            "player,4250,5011,1500,4990,Alex,33,20|20|Alex|||||2",
        ] {
            let row = parse(sample).unwrap_or_else(|| panic!("{sample}"));
            let actor = match row.detail {
                Detail::Actor(actor) => actor,
                Detail::Basic => Living::default(),
                _ => panic!("wrong actor details"),
            };
            assert!(row.player_allowed(actor, &Config::default()));
            if row.label.is_empty() {
                assert!(row
                    .name_tag(actor, &Config::default(), INK, Caja::default())
                    .is_none());
            }
        }
        assert!(parse("player,4250,5011,1500,4990,,33,|||||||9").is_none());
    }

    #[test]
    fn status_after_notice_and_48_markers_and_compact_labels() {
        let markers = "point,1,2,0,0,0\n".repeat(48);
        let frame = format!("notice,0,0,0,0,test\n{markers}status,0,0,0,0,projection\n");
        assert_eq!(Screen::sample(&frame).status(), Some("projection"));
        assert_eq!(Screen::sample(&markers).status(), None);
        let anchor = Caja::nueva(110, 80, 160, 140);
        let mut layout = LabelLayout::new(250, 200);
        let first = layout.place(anchor, 120, 23, false).unwrap();
        layout.occupied.push(first);
        let second = layout.place(anchor, 120, 23, false).unwrap();
        assert!(!first.solapa(second));
        let small = LabelLayout::new(60, 25)
            .place(anchor, 180, 32, false)
            .unwrap();
        assert!(small.l >= 0 && small.r <= 60 && small.t >= 0 && small.b <= 25);
        assert_ne!(visible_color(rgb(255, 0, 255)), rgb(255, 0, 255));
    }

    #[test]
    fn labels_avoid_clipped_anchors_and_neighbouring_markers() {
        let mut layout = LabelLayout::new(320, 180);
        for (target, below) in [
            (Caja::nueva(140, 2, 180, 75), false),
            (Caja::nueva(140, 105, 180, 178), true),
        ] {
            let label = layout.place(target, 120, 23, below).unwrap();
            assert!(!label.solapa(target));
            assert_eq!((label.l + label.r) / 2, 160);
        }
        let target = Caja::nueva(141, 64, 179, 112);
        let neighbour = Caja::nueva(117, 24, 183, 62);
        layout.markers.push(neighbour);
        let label = layout.place(target, 92, 20, false).unwrap();
        assert!(label.t > target.b);
        assert!(!label.solapa(neighbour));
    }

    #[test]
    fn crowded_labels_use_both_sides_without_overwriting_each_other() {
        let mut layout = LabelLayout::new(320, 130);
        let target = Caja::nueva(142, 34, 178, 96);
        // A widget above and the crosshair below leave only the sides free.
        layout
            .occupied
            .extend([Caja::nueva(86, 0, 234, 30), Caja::nueva(82, 100, 238, 130)]);
        for _ in 0..6 {
            let tag = layout.place(target, 100, 20, false).unwrap();
            assert!(tag.l >= 2 && tag.t >= 2 && tag.r <= 318 && tag.b <= 128);
            assert!(!target.solapa(tag));
            assert!(layout.occupied.iter().all(|other| !other.solapa(tag)));
            layout.occupied.push(expand(tag, 1));
        }
        layout.occupied.push(Caja::nueva(0, 0, 320, 130));
        assert!(layout.place(target, 100, 20, false).is_none());
    }

    #[test]
    fn edge_markers_keep_a_visible_outline_and_minimum_size() {
        for (w, h) in [(32, 24), (180, 68), (854, 480), (1920, 1080)] {
            for (x, y) in [(0, 0), (0, h), (w, 0), (w, h)] {
                let marker = fit_marker(Caja::nueva(x - 4, y - 4, x + 4, y + 4), w, h);
                assert!(marker.l >= 2 && marker.r <= w - 2 && marker.t >= 2 && marker.b <= h - 2);
                assert_eq!((marker.ancho(), marker.alto()), (8, 8));
            }
            let close = fit_marker(Caja::nueva(-8, -5, w + 8, h + 5), w, h);
            assert_eq!(close, Caja::nueva(2, 2, w - 2, h - 2));
        }
    }

    fn with_surface(w: i32, h: i32, draw: impl FnOnce(HDC, *mut u32, usize)) {
        use std::ptr::null_mut;
        use windows_sys::Win32::Graphics::Gdi::{
            CreateCompatibleDC, CreateDIBSection, DeleteDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
            DIB_RGB_COLORS,
        };
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let mut data = null_mut();
            let image = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
            assert!(!image.is_null());
            let old = SelectObject(dc, image);
            let count = (w * h) as usize;
            draw(dc, data.cast::<u32>(), count);
            SelectObject(dc, old);
            DeleteObject(image);
            DeleteDC(dc);
        }
    }

    #[test]
    fn trajectory_line_keeps_the_selected_start_and_impact_colors() {
        let mut cfg = Config::default();
        let id = "trajectories";
        set(&mut cfg, id, "style", 1);
        set(&mut cfg, id, "size", 4);
        for (key, rgb) in [
            ("color", 0x12abcd),
            ("aim_color", 0x345678),
            ("target_color", 0xfedcba),
        ] {
            set(&mut cfg, id, key, crate::visuales::RGB_EXACTO | rgb);
        }
        let scene = Screen::sample("point,2500,5000,0,0,aim\npoint,7500,5000,0,0,target\n");
        let pixels = render_sample(&scene, &cfg);
        for (x, expected) in [(60, 0x345678), (120, 0x12abcd), (180, 0xfedcba)] {
            assert_eq!(pixels[80 * 240 + x] & 0xffffff, expected);
        }
    }

    fn render_sample(screen: &Screen, cfg: &Config) -> Vec<u32> {
        use windows_sys::Win32::Graphics::Gdi::GdiFlush;
        let mut result = Vec::new();
        with_surface(240, 160, |dc, data, count| unsafe {
            std::slice::from_raw_parts_mut(data, count).fill(0xff00ff);
            screen.draw(dc, 240, 160, &tema(cfg.acento), cfg);
            GdiFlush();
            result = std::slice::from_raw_parts(data, count).to_vec();
        });
        result
    }

    #[test]
    fn each_scene_color_survives_reload_and_changes_preview_and_live_pixels() {
        use crate::visuales::{Control, ESQUEMAS, RGB_EXACTO};
        for &(id, options) in ESQUEMAS {
            if modules::extension(id) & VISUALS == 0 {
                continue;
            }
            for &op in options
                .iter()
                .filter(|op| matches!(op.tipo, Control::Color))
            {
                let mut cfg = Config::default();
                if id == "chest_esp" {
                    if let Some(kind) = op.clave.strip_suffix("_color") {
                        set(&mut cfg, id, kind, 1);
                    }
                } else if op.clave == "fill_color" {
                    set(&mut cfg, id, "fill", 70);
                }
                let preview = Screen::preview_for(id, op.clave);
                let before = render_sample(&preview, &cfg);
                cfg.visuales.set(id, op, RGB_EXACTO | 0x73f8bc);
                let custom = render_sample(&preview, &cfg);
                assert!(before != custom, "no color change in {id}.{}", op.clave);
                let restored = Config::parsear(&cfg.a_json());
                assert_eq!(
                    restored.visuales.color_for(id, op.clave, 0),
                    rgb(115, 248, 188)
                );
                let mut live = Screen::sample(&preview.frame);
                live.mask = preview.mask;
                assert!(
                    custom == render_sample(&live, &restored),
                    "live mismatch for {id}.{}",
                    op.clave
                );
            }
        }
    }

    #[test]
    fn block_style_and_color_changes_leave_no_stale_fill_or_tracer() {
        let id = "block_esp";
        let mut cfg = Config::default();
        let mut scene = Screen::sample("block,5000,5000,2000,2000,Stone,25");
        scene.mask = modules::extension(id);
        set(
            &mut cfg,
            id,
            "color",
            crate::visuales::RGB_EXACTO | 0x32e567,
        );
        set(
            &mut cfg,
            id,
            "fill_color",
            crate::visuales::RGB_EXACTO | 0x99ccee,
        );
        set(&mut cfg, id, "fill", 100);
        set(&mut cfg, id, "tracer", 1);
        let colored = render_sample(&scene, &cfg);
        assert_eq!(colored[80 * 240 + 96] & 0xffffff, 0x32e567);
        assert_eq!(colored[80 * 240 + 120] & 0xffffff, 0x99ccee);
        assert_ne!(colored[120 * 240 + 120], 0xff00ff);
        set(&mut cfg, id, "style", 1);
        let label_only = render_sample(&scene, &cfg);
        assert!(label_only[..64 * 240].iter().any(|&p| p != 0xff00ff));
        assert!(label_only[64 * 240..].iter().all(|&p| p == 0xff00ff));
        scene.received = Some(Instant::now() - Duration::from_secs(1));
        assert!(render_sample(&scene, &cfg).iter().all(|&p| p == 0xff00ff));
    }

    #[test]
    fn previews_exercise_grouping_range_flags_and_all_three_indicator_modes() {
        let mut cfg = Config::default();
        for (id, key, value) in [
            ("item_esp", "group", 1),
            ("player_esp", "enemy", 1),
            ("player_esp", "hide_bots", 1),
            ("name_tags", "hide_bots", 1),
            ("pointers", "range", 4),
            ("player_esp", "range", 4),
            ("block_esp", "range", 1),
            ("chest_esp", "range", 4),
            ("item_esp", "range", 4),
            ("indicators", "range", 4),
        ] {
            let preview = Screen::preview_for(id, key);
            let before = render_sample(&preview, &cfg);
            let mut changed = cfg.clone();
            set(&mut changed, id, key, value);
            let after = render_sample(&preview, &changed);
            assert!(before != after, "preview did not reflect {id}.{key}");
            if key != "group" {
                // A hint in the preview is never an extra live marker.
                let mut live = Screen::sample(&preview.frame);
                live.mask = preview.mask;
                assert!(render_sample(&live, &changed)
                    .iter()
                    .all(|&p| p == 0xff00ff));
            }
        }
        let preview = Screen::preview_for("indicators", "mode");
        set(&mut cfg, "indicators", "label", 0);
        let [all, approaching, hit] = [0, 1, 2].map(|mode| {
            set(&mut cfg, "indicators", "mode", mode);
            render_sample(&preview, &cfg)
                .iter()
                .filter(|&&p| p != 0xff00ff)
                .count()
        });
        assert!(all > approaching && approaching > hit && hit > 0);
    }

    #[test]
    fn label_highlights_and_shading_stay_inside_the_surface() {
        use windows_sys::Win32::Graphics::Gdi::GdiFlush;
        with_surface(120, 52, |dc, data, count| unsafe {
            let key = 0xff00ff;
            std::slice::from_raw_parts_mut(data, count).fill(key);
            let bounds = Caja::nueva(10, 8, 110, 44);
            label_surface(dc, bounds, rgb(136, 188, 255));
            GdiFlush();
            let pixels = std::slice::from_raw_parts(data, count);
            let blue = |y: usize| pixels[y * 120 + 60] & 255;
            assert!(blue(9) > blue(12) && blue(12) > blue(37) && blue(37) > blue(42));
            assert!(pixels.iter().enumerate().all(|(i, px)| {
                bounds.contiene((i % 120) as i32, (i / 120) as i32) || *px == key
            }));
            assert_ne!(caption_color(INK), INK);
            assert_eq!(caption_color(LIGHT), LIGHT);
        });
    }

    #[test]
    fn ping_options_apply_to_preview_and_live_captions() {
        use windows_sys::Win32::Graphics::Gdi::GdiFlush;
        let (w, h) = (240, 90);
        let mut cfg = Config::default();
        let palette = tema(cfg.acento);
        let id = "ping_fix";
        set(&mut cfg, id, "position", 1);
        let preview = Screen::preview_for(id, "color");
        let mut live = Screen::sample("status,0,0,0,0,ok\nping,0,0,0,0,42\n");
        live.mask = modules::extension(id);
        let key = 0xff00ff;
        with_surface(w, h, |dc, data, count| unsafe {
            let draw = |screen: &Screen, cfg: &Config| {
                std::slice::from_raw_parts_mut(data, count).fill(key);
                screen.draw(dc, w, h, &palette, cfg);
                GdiFlush();
                std::slice::from_raw_parts(data, count).to_vec()
            };
            let area = |pixels: &[u32]| pixels.iter().filter(|&&p| p != key).count();
            set(&mut cfg, id, "size", 11);
            let compact = draw(&preview, &cfg);
            set(&mut cfg, id, "size", 20);
            let large = draw(&preview, &cfg);
            assert!(area(&large) > area(&compact));
            set(
                &mut cfg,
                id,
                "color",
                crate::visuales::RGB_EXACTO | 0x56eab2,
            );
            let tinted = draw(&preview, &cfg);
            assert_eq!(tinted, draw(&live, &cfg));
            assert!(tinted.iter().any(|p| p & 0xffffff == 0x56eab2));
            assert!(tinted != large);
            set(&mut cfg, id, "background", 0);
            let plain = draw(&preview, &cfg);
            assert_eq!(plain, draw(&live, &cfg));
            assert!(area(&plain) > 40 && area(&plain) < area(&tinted));
        });
    }

    #[test]
    fn single_visible_v6_player_paints_both_wire_edges_and_health_at_720p() {
        use windows_sys::Win32::Graphics::Gdi::GdiFlush;
        let mut scene = Screen::sample(concat!(
            "status,0,0,0,0,ok\n",
            "player,3919,5800,792,4411,SamplePlayer,23,18|20|Display Sample Name|Helmet+Armor+Boots||0|\n"
        ));
        scene.pid = 123;
        scene.mask = 137363456;
        assert_eq!(scene.resumen(), "ok · players 1 · blocks 0 · other 0");
        let cfg = Config::parsear(
            r#"{"visual_player_esp_style":2,"visual_player_esp_box":1,"visual_player_esp_width":2,"visual_player_esp_health":1,"visual_player_esp_color":0,"visual_player_esp_range":64}"#,
        );
        let (w, h) = (1280, 720);
        with_surface(w, h, |dc, data, count| unsafe {
            // Paint over the actual window transparency key, not a black canvas.
            for accent in [tema(cfg.acento).acento, rgb(255, 0, 255)] {
                let mut palette = tema(cfg.acento);
                palette.acento = accent;
                std::slice::from_raw_parts_mut(data, count).fill(0xff00ff);
                scene.draw(dc, w, h, &palette, &cfg);
                GdiFlush();
                let pixels = std::slice::from_raw_parts(data, count);
                let pixel = |x: usize, y: usize| pixels[y * w as usize + x] & 0xffffff;
                let tint = visible_color(accent).swap_bytes() >> 8;
                assert_ne!(tint, 0xff00ff);
                // Projected extents are x=451..551 and y=259..575. The
                // schematic wireframe offsets the front face by 13 pixels.
                for edge in [451, 551] {
                    let rows = (259..575)
                        .filter(|&y| (edge - 2..=edge + 2).any(|x| pixel(x, y) == tint))
                        .count();
                    assert!(rows > 270, "wire edge {edge} painted {rows} rows");
                }
                let health = (259..575)
                    .filter(|&y| {
                        let p = pixel(446, y);
                        ((p >> 8) & 255) > (p & 255) && ((p >> 8) & 255) > (p >> 16)
                    })
                    .count();
                assert_eq!(health, 284);
            }
        });
    }

    #[test]
    fn every_marker_preview_paints_without_a_game_or_bridge() {
        use windows_sys::Win32::Graphics::Gdi::GdiFlush;
        let (w, h) = (180, 68);
        let cfg = Config::default();
        let palette = tema(cfg.acento);
        with_surface(w, h, |dc, data, count| unsafe {
            std::ptr::write_bytes(data.cast::<u32>(), 0, count);
            density(dc, Caja::nueva(0, 0, 8, 8), rgb(255, 0, 0), 25);
            GdiFlush();
            let pixels = std::slice::from_raw_parts(data.cast::<u32>(), count);
            assert_eq!(
                pixels.iter().filter(|&&p| p & 0xffffff == 0xff0000).count(),
                16
            );
            assert_eq!(pixels.iter().filter(|&&p| p != 0).count(), 16);
            let mut compact = LabelLayout::new(w, h);
            compact.occupied.push(Caja::nueva(90, 0, w, h));
            let tag = Label::new(
                Caja::nueva(32, 33, 42, 55),
                "Alex\nLong equipment list too wide for this preview".to_owned(),
                palette.acento,
            );
            tag.paint(dc, &mut compact);
            assert_eq!(compact.occupied.len(), 2);
            assert!(compact.occupied[1].r <= 90);
            let strip = health_bar(
                dc,
                Caja::nueva(2, 2, w - 2, h - 2),
                Living {
                    hp: 20,
                    maximum: 20,
                    ..Living::default()
                },
                w,
            );
            assert!(strip.l >= 2 && strip.r <= w - 2);
            GdiFlush();
            let pixels = std::slice::from_raw_parts(data.cast::<u32>(), count);
            let pixel = pixels[(35 * w + strip.l + 2) as usize];
            assert_eq!(pixel & 0xffffff, 0x5bed90);
            for (position, expected_third) in [(0, 2), (1, 1), (2, 0)] {
                let mut ping_cfg = Config::default();
                set(&mut ping_cfg, "ping_fix", "position", position);
                let mut waiting = Screen::sample("status,0,0,0,0,ok\n");
                waiting.mask = modules::extension("ping_fix");
                std::ptr::write_bytes(data.cast::<u32>(), 0, count);
                waiting.draw(dc, w, h, &palette, &ping_cfg);
                GdiFlush();
                let pixels = std::slice::from_raw_parts(data.cast::<u32>(), count);
                let painted: Vec<_> = pixels
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| **p != 0)
                    .map(|(i, _)| i % w as usize)
                    .collect();
                assert!(painted.len() > 40);
                let center = painted.iter().sum::<usize>() / painted.len();
                assert_eq!(center * 3 / w as usize, expected_third);
            }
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
        });
    }
}
