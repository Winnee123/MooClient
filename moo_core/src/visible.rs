//! One frame of first-person HUD annotations, local to this Windows session.
//! Pagefile-backed mapping, no world/player history. The agent is the sole
//! writer. Sequence changes let the HUD discard partially written frames.
use crate::{grafico::*, hud, modules};
use std::{
    cell::RefCell,
    sync::atomic::{
        AtomicU32,
        Ordering::{AcqRel, Acquire, Relaxed, Release},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    Graphics::Gdi::HDC,
    System::Memory::*,
};

const LIMIT: usize = 4096;
const WORDS: usize = LIMIT / 4 + 2;
const VISUALS: u32 = 0x1ff << 20;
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
                    .filter(|ms| now_ms.abs_diff(*ms) <= 300)
                {
                    self.received =
                        now.checked_sub(Duration::from_millis(now_ms.saturating_sub(ms)));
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
                .is_some_and(|ts| now.saturating_duration_since(ts) > Duration::from_millis(300))
        {
            self.frame.clear();
            return true;
        }
        changed
    }
    #[cfg(test)]
    pub(crate) fn sample(rows: &str) -> Self {
        Self {
            mask: VISUALS,
            frame: rows.to_owned(),
            ..Default::default()
        }
    }

    pub unsafe fn draw(&self, hdc: HDC, w: i32, h: i32, tema: &Tema) {
        if w < 100 || h < 80 {
            return;
        }
        let active = |name| self.mask & modules::extension(name) != 0;
        for row in self.frame.lines().take(49) {
            let Some((kind, [u, v, width, height], label)) = parse(row) else {
                continue;
            };
            let (x, y) = (u * w / 10000, v * h / 10000);
            let (dx, dy) = ((width * w / 20000).max(3), (height * h / 20000).max(3));
            let label_at = |x: i32, y: i32, s: &str| {
                let dx = (s.len() as i32 * 4 + 10).min(w / 2);
                let x = x.clamp(dx, w - dx);
                let y = y.clamp(10, h - 10);
                hud::etiqueta(hdc, Caja::nueva(x - dx, y - 10, x + dx, y + 10), s, tema);
            };
            match kind {
                "player" => {
                    if active("player_esp") {
                        contorno(
                            hdc,
                            Caja::nueva(x - dx, y - dy, x + dx, y + dy),
                            tema.acento,
                            1,
                        );
                    }
                    if active("name_tags") && !label.is_empty() {
                        label_at(x, y - dy - 12, label);
                    }
                    if active("pointers") {
                        pintar_circulo(hdc, x, y + dy + 6, 4, tema.acento_claro, tema.fondo);
                    }
                }
                "point" if active("trajectories") => {
                    pintar_circulo(hdc, x, y, 2, tema.acento_claro, tema.fondo)
                }
                "item" | "block" | "chest"
                    if match kind {
                        "block" => active("block_esp"),
                        "chest" => active("chest_esp"),
                        _ => active("item_esp"),
                    } =>
                {
                    contorno(
                        hdc,
                        Caja::nueva(x - dx, y - dy, x + dx, y + dy),
                        tema.acento_claro,
                        1,
                    );
                    if !label.is_empty() {
                        label_at(x, y - dy - 12, label);
                    }
                }
                "projectile" if active("indicators") => {
                    pintar_circulo(hdc, x, y, 5, rgb(255, 156, 70), tema.fondo)
                }
                "ping" if active("ping_fix") => {
                    if let Ok(ms) = label.parse::<u32>() {
                        label_at(w - 55, h - 24, &format!("{ms} ms"));
                    }
                }
                "notice" if active("friends") => label_at(w / 2, h * 3 / 4, label),
                _ => (),
            }
        }
    }
}

fn parse(row: &str) -> Option<(&str, [i32; 4], &str)> {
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
    if fields.next().is_some()
        || label.len() > 48
        || !label.bytes().all(|b| (32..=126).contains(&b))
    {
        return None;
    }
    Some((kind, dims, label))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_frames_expire_and_follow_the_active_game() {
        let pid = std::process::id();
        let now = Instant::now();
        let mut screen = Screen::default();
        let frame = format!(
            "{}\nplayer,5100,4000,200,450,test\n",
            crate::bridge::epoch_ms()
        );
        assert!(publish(frame.as_bytes()));
        assert!(screen.update(pid, VISUALS, now));
        assert!(screen.frame.contains("test"));
        assert!(!screen.update(pid, VISUALS, now));
        assert!(screen.update(pid, VISUALS, now + Duration::from_millis(310)));
        assert!(screen.frame.is_empty());
        assert!(publish(frame.as_bytes()));
        assert!(screen.update(pid, VISUALS, now));
        assert!(screen.update(pid + 1, VISUALS, now));
        assert!(screen.frame.is_empty());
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
}
