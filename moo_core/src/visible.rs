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
        CreatePen, CreateSolidBrush, DeleteObject, GetTextExtentPoint32W, IntersectClipRect,
        Polygon, Polyline, RestoreDC, SaveDC, SelectObject, SetBkMode, DT_CENTER, DT_END_ELLIPSIS,
        FW_SEMIBOLD, HDC, HFONT, PS_SOLID, TRANSPARENT,
    },
    System::Memory::*,
};

const LIMIT: usize = 4096;
const WORDS: usize = LIMIT / 4 + 2;
pub(crate) const VISUALS: u32 = 0x1ff << 20;
const MAX_ROWS: usize = 50; // 48 markers, one notice and one status
const MAX_AGE: Duration = Duration::from_millis(300);
const INK: u32 = rgb(12, 13, 19);
struct View(
    MEMORY_MAPPED_VIEW_ADDRESS,
    windows_sys::Win32::Foundation::HANDLE,
);
impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(self.0);
            CloseHandle(self.1);
        }
    }
}
impl View {
    fn new(pid: u32, writer: bool) -> Option<Self> {
        let name = a_utf16(&format!(r"Local\MooClient.Hud.v4.{pid}"));
        let size = WORDS * 4;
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
            Some(Self(view, handle))
        }
    }
    fn data(&self) -> &[AtomicU32; WORDS] {
        // MapViewOfFile guarantees page alignment and the exact minimum size.
        unsafe { &*self.0.Value.cast::<[AtomicU32; WORDS]>() }
    }
    fn write(&self, bytes: &[u8]) {
        let d = self.data();
        let seq = d[0].load(Relaxed) | 1;
        d[0].swap(seq, AcqRel);
        let old_len = (d[1].load(Relaxed) as usize).min(LIMIT);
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
    }
    fn read(&self, last: u32) -> Option<(u32, String)> {
        let d = self.data();
        let seq = d[0].load(Acquire);
        if seq & 1 != 0 || seq == last {
            return None;
        }
        let n = d[1].load(Relaxed) as usize;
        if n > LIMIT {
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
            *view = View::new(std::process::id(), true);
        }
        let Some(v) = view.as_ref() else {
            return false;
        };
        v.write(bytes);
        true
    })
}

#[derive(Default)]
pub(crate) struct Screen {
    view: Option<View>,
    pid: u32,
    last: u32,
    mask: u32,
    frame: String,
    received: Option<Instant>,
    retry: Option<Instant>,
}
impl Screen {
    pub fn update(&mut self, pid: u32, permissions: u32, now: Instant) -> bool {
        let mask = permissions & (VISUALS | modules::extension("friends"));
        let changed = pid != self.pid || mask != self.mask;
        if changed {
            *self = Self {
                pid,
                mask,
                ..Default::default()
            };
        }
        if mask == 0 || pid == 0 {
            return changed;
        }
        if self.view.is_none() && self.retry.map_or(true, |retry| now >= retry) {
            self.view = View::new(pid, false);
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
            "name_tags" => "player,5000,6600,1200,1000,Alex,36",
            "player_esp" => "player,5000,5000,1600,6700,Alex,36",
            "pointers" => "player,5000,3900,700,300,Alex,36",
            "item_esp" => "item,5000,6500,1250,3000,Apple,24",
            "block_esp" => "block,5000,6500,1650,4200,Stone,32",
            "chest_esp" => "chest,5000,6500,2000,3700,Chest,38",
            "indicators" => "projectile,5000,6500,0,0,Incoming,33",
            "ping_fix" => "ping,0,0,0,0,42",
            "trajectories" => concat!(
                "point,1200,7400,0,0,0\npoint,2100,5400,0,0,0\npoint,3100,3800,0,0,0\n",
                "point,4100,2900,0,0,0\npoint,5100,2700,0,0,0\npoint,6100,3300,0,0,0\n",
                "point,7100,4400,0,0,0\npoint,8000,6000,0,0,0\npoint,8800,7800,0,0,0"
            ),
            _ => return Self::default(),
        };
        Self {
            mask: modules::extension(id),
            frame: rows.to_owned(),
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
        for line in self.frame.lines().take(MAX_ROWS) {
            let Some(row) = parse(line) else {
                previous = None;
                continue;
            };
            // Only connect consecutive, verified trajectory samples in this frame.
            if row.kind != "point" {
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
                "player" => {
                    if active("player_esp") {
                        frame_box(
                            hdc,
                            bounds,
                            color("player_esp"),
                            size("player_esp", "width", 1, 4),
                            settings.get("player_esp", "style") == 1,
                        );
                    }
                    // An empty name means that Minecraft withheld the name tag.
                    if !row.label.is_empty() && active("name_tags") {
                        labels.push(Label {
                            bounds,
                            text: row.text(settings.on("name_tags", "distance")),
                            color: color("name_tags"),
                            font: size("name_tags", "size", 11, 20),
                            background: settings.on("name_tags", "background"),
                        });
                    }
                    if active("pointers") {
                        let radius = size("pointers", "size", 3, 12);
                        let y = (bounds.b + radius + 4).min((h - radius - 2).max(radius));
                        let tint = color("pointers");
                        if settings.get("pointers", "style") == 1 {
                            shape(
                                hdc,
                                &[
                                    POINT {
                                        x: x - radius,
                                        y: y + radius,
                                    },
                                    POINT { x, y: y - radius },
                                    POINT {
                                        x: x + radius,
                                        y: y + radius,
                                    },
                                    POINT {
                                        x,
                                        y: y + radius / 2,
                                    },
                                ],
                                tint,
                            );
                        } else {
                            dot(hdc, x, y, radius, tint);
                        }
                    }
                }
                "item" | "block" | "chest" => {
                    let id = match row.kind {
                        "block" => "block_esp",
                        "chest" => "chest_esp",
                        _ => "item_esp",
                    };
                    if id == "block_esp" {
                        if self.mask & modules::extension(id) == 0 {
                            continue;
                        }
                    } else if !active(id) {
                        continue;
                    }
                    let style = settings.get(id, "style");
                    let tint = color(id);
                    if style != 1 {
                        frame_box(hdc, bounds, tint, size(id, "width", 1, 4), false);
                    }
                    if style != 2 && !row.label.is_empty() {
                        labels.push(Label::new(
                            bounds,
                            row.text(settings.on(id, "distance")),
                            tint,
                        ));
                    }
                }
                "point" if self.mask & modules::extension("trajectories") != 0 => {
                    let tint = color("trajectories");
                    let radius = size("trajectories", "size", 1, 6);
                    if settings.get("trajectories", "style") == 1 {
                        let current = POINT { x, y };
                        if let Some(start) = previous {
                            stroke(hdc, &[start, current], tint, radius);
                        } else {
                            dot(hdc, x, y, radius, tint);
                        }
                        previous = Some(current);
                    } else {
                        dot(hdc, x, y, radius, tint);
                    }
                }
                "projectile" if active("indicators") => {
                    let radius = size("indicators", "size", 3, 12);
                    let tint = color("indicators");
                    shape(
                        hdc,
                        &[
                            POINT {
                                x,
                                y: y - radius - 1,
                            },
                            POINT {
                                x: x + radius + 1,
                                y,
                            },
                            POINT {
                                x,
                                y: y + radius + 1,
                            },
                            POINT {
                                x: x - radius - 1,
                                y,
                            },
                        ],
                        tint,
                    );
                    if settings.on("indicators", "label") && !row.label.is_empty() {
                        labels.push(Label::new(
                            Caja::nueva(x - radius, y - radius, x + radius, y + radius),
                            row.label.to_owned(),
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

struct Row<'a> {
    kind: &'a str,
    dims: [i32; 4],
    label: &'a str,
    distance: Option<u32>,
}

impl Row<'_> {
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
        if let Some(d) = self.distance.filter(|_| show_distance) {
            format!("{label}  {}.{} m", d / 10, d % 10)
        } else {
            label.to_owned()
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
            if matches!(kind, "player" | "item" | "block" | "chest" | "projectile")
                && value.bytes().all(|b| b.is_ascii_digit()) =>
        {
            Some(value.parse().ok()?)
        }
        _ => return None,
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
    background: bool,
}

impl Label {
    fn new(bounds: Caja, text: String, color: u32) -> Self {
        Self {
            bounds,
            text,
            color,
            font: 13,
            background: true,
        }
    }

    unsafe fn paint(&self, hdc: HDC, w: i32, h: i32, occupied: &mut Vec<Caja>) {
        let font = label_font(self.font);
        let text = a_utf16(&self.text);
        let mut measured = SIZE::default();
        let old = SelectObject(hdc, font);
        GetTextExtentPoint32W(hdc, text.as_ptr(), (text.len() - 1) as i32, &mut measured);
        SelectObject(hdc, old);
        let bounds = place_label(
            self.bounds,
            measured.cx + 16,
            measured.cy.max(self.font) + 6,
            w,
            h,
            occupied,
        );
        occupied.push(bounds);
        let caption = Caja::nueva(bounds.l + 5, bounds.t, bounds.r - 5, bounds.b);
        let format = DT_CENTER | DT_END_ELLIPSIS;
        if self.background {
            pintar_relleno(hdc, bounds, 5, rgb(24, 25, 33), INK, 1);
        } else {
            for (x, y) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                escribir(
                    hdc,
                    &self.text,
                    Caja::nueva(caption.l + x, caption.t + y, caption.r + x, caption.b + y),
                    font,
                    INK,
                    format,
                );
            }
        }
        escribir(
            hdc,
            &self.text,
            caption,
            font,
            visible_color(self.color),
            format,
        );
    }
}

fn place_label(anchor: Caja, width: i32, height: i32, w: i32, h: i32, occupied: &[Caja]) -> Caja {
    let width = width.min(w - 4);
    let height = height.min(h - 4);
    let x = ((anchor.l + anchor.r - width) / 2).clamp(2, w - width - 2);
    let above = anchor.t - height - 4;
    let below = anchor.b + 4;
    let mut best = None;
    for step in 0..4 {
        for y in [above - step * (height + 3), below + step * (height + 3)] {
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
        let first = place_label(anchor, 120, 23, 250, 200, &[]);
        let second = place_label(anchor, 120, 23, 250, 200, &[first]);
        assert!(!first.solapa(second));
        let small = place_label(anchor, 180, 32, 60, 25, &[]);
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
            SelectObject(dc, old);
            DeleteObject(image);
            DeleteDC(dc);
        }
    }
}
