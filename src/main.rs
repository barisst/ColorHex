//! Color Hex — gizli, hafif renk seçici.
//!
//! * Windows açılışında otomatik başlar (HKCU\...\Run).
//! * Arka planda pencere/simge olmadan bekler; boşta CPU kullanmaz (GetMessage ile uyur, EcoQoS açık).
//! * Kısayol (varsayılan Win+C) → imleç yanında yuvarlak büyüteç + renk kodu + kare renk önizlemesi.
//! * Sol tık → kod panoya kopyalanır, "Panoya kopyalandı" yazar ve kapanır.
//! * Sağ tık (seçici açıkken) → Ayarlar penceresi. Esc / tekrar kısayol → iptal.
//! * Ayarlar exe'nin yanındaki ColorHex.ini dosyasında saklanır (taşınabilir).
//!
//! Komut satırı: --quit, --uninstall, --no-autostart, --hook, --settings

#![windows_subsystem = "windows"]

mod lang;

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering::SeqCst};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const APP_NAME: &str = "ColorHexRust";
const MAIN_CLASS: &str = "ColorHexRust.Main";
const MAG_CLASS: &str = "ColorHexRust.Magnifier";
const SET_CLASS: &str = "ColorHexRust.Settings";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

const WM_APP_TOGGLE: u32 = WM_APP + 1;
const WM_APP_MOVE: u32 = WM_APP + 2;
const WM_APP_PICK: u32 = WM_APP + 3;
const WM_APP_CANCEL: u32 = WM_APP + 4;
const WM_APP_MOUSE_RELEASED: u32 = WM_APP + 5;
const WM_APP_SETTINGS: u32 = WM_APP + 6;
const WM_APP_CAPTURE: u32 = WM_APP + 7;

const HOTKEY_ID: i32 = 1;
const TIMER_REFRESH: usize = 1;
const TIMER_HIDE: usize = 2;
const REFRESH_MS: u32 = 50;
const COPIED_MS: u32 = 900;

const GRID: i32 = 15;
const VK_DUMMY: u16 = 0xE8;

// ayar penceresi kontrol kimlikleri
const ID_HOTKEY: i32 = 101;
const ID_FORMAT: i32 = 102;
const ID_HASH: i32 = 103;
const ID_AUTOSTART: i32 = 104;
const ID_CLOSE: i32 = 105;
const ID_EXIT: i32 = 106;
const ID_HINT: i32 = 107;
const ID_LANG: i32 = 108;

const FORMATS: [&str; 6] = [
    "HEX  (FF8800)",
    "RGB  rgb(255, 136, 0)",
    "RGB  255, 136, 0",
    "HSL  hsl(32, 100%, 50%)",
    "HSV  hsv(32, 100%, 100%)",
    "CMYK  cmyk(0%, 47%, 100%, 0%)",
];

static MAIN_HWND: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static SETTINGS_HWND: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static KB_HOOK: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static MOUSE_HOOK: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static KB_ALWAYS: AtomicBool = AtomicBool::new(false);
static FORCE_HOOK: AtomicBool = AtomicBool::new(false);
static HK_VK: AtomicU32 = AtomicU32::new(0x43);
static HK_MODS: AtomicU32 = AtomicU32::new(MOD_WIN as u32);
static CAPTURING: AtomicBool = AtomicBool::new(false);
static VISIBLE: AtomicBool = AtomicBool::new(false);
static PICKING: AtomicBool = AtomicBool::new(false);
static MOVE_PENDING: AtomicBool = AtomicBool::new(false);
static SWALLOW_KEY: AtomicBool = AtomicBool::new(false);
static SWALLOW_LUP: AtomicBool = AtomicBool::new(false);
static SWALLOW_RUP: AtomicBool = AtomicBool::new(false);

static LANG_SEL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[allow(non_snake_case)]
fn L() -> &'static lang::Lang {
    lang::get(LANG_SEL.load(SeqCst))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn post(msg: u32) {
    post_wl(msg, 0, 0)
}

fn post_wl(msg: u32, wp: usize, lp: isize) {
    unsafe { PostMessageW(MAIN_HWND.load(SeqCst), msg, wp, lp) };
}

// ───────────────────────────── ayarlar ─────────────────────────────

#[derive(Clone, Copy)]
struct Config {
    mods: u32,
    vk: u32,
    format: usize,
    hash: bool,
    autostart: bool,
    lang: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config { mods: MOD_WIN as u32, vk: 0x43, format: 0, hash: false, autostart: true, lang: 0 }
    }
}

thread_local! {
    static CFG: RefCell<Config> = RefCell::new(Config::default());
}

fn cfg() -> Config {
    CFG.with(|c| *c.borrow())
}

fn set_cfg(f: impl FnOnce(&mut Config)) {
    CFG.with(|c| f(&mut c.borrow_mut()));
    save_config();
}

fn config_path() -> std::path::PathBuf {
    let exe = std::path::PathBuf::from(exe_path());
    exe.with_file_name("ColorHex.ini")
}

fn load_config() -> Config {
    let mut c = Config::default();
    if let Ok(txt) = std::fs::read_to_string(config_path()) {
        for line in txt.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "hotkey_mods" => c.mods = v.parse().unwrap_or(c.mods),
                "hotkey_vk" => c.vk = v.parse().unwrap_or(c.vk),
                "format" => c.format = v.parse::<usize>().unwrap_or(0).min(FORMATS.len() - 1),
                "hash" => c.hash = v == "1",
                "autostart" => c.autostart = v != "0",
                "language" => c.lang = v.parse::<usize>().unwrap_or(0).min(lang::NAMES.len()),
                _ => {}
            }
        }
    }
    if c.mods & 0xF == 0 || c.vk == 0 {
        c.mods = MOD_WIN as u32;
        c.vk = 0x43;
    }
    c
}

fn save_config() {
    let c = cfg();
    let txt = format!(
        "; Color Hex settings\r\nhotkey_mods={}\r\nhotkey_vk={}\r\nformat={}\r\nhash={}\r\nautostart={}\r\nlanguage={}\r\n",
        c.mods, c.vk, c.format, c.hash as u8, c.autostart as u8, c.lang
    );
    let _ = std::fs::write(config_path(), txt);
}

// ───────────────────────────── renk formatları ─────────────────────────────

fn hsl_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let l = (max + min) / 2.0;
    let sl = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    let sv = if max == 0.0 { 0.0 } else { d / max };
    (h, sl, l, sv, max)
}

fn format_color(c: (u8, u8, u8), cfg: &Config) -> String {
    let (r, g, b) = c;
    let p = |v: f32| (v * 100.0).round() as i32;
    match cfg.format {
        1 => format!("rgb({r}, {g}, {b})"),
        2 => format!("{r}, {g}, {b}"),
        3 => {
            let (h, s, l, _, _) = hsl_hsv(r, g, b);
            format!("hsl({}, {}%, {}%)", h.round() as i32 % 360, p(s), p(l))
        }
        4 => {
            let (h, _, _, s, v) = hsl_hsv(r, g, b);
            format!("hsv({}, {}%, {}%)", h.round() as i32 % 360, p(s), p(v))
        }
        5 => {
            let (rf, gf, bf) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
            let k = 1.0 - rf.max(gf).max(bf);
            let f = |x: f32| if k >= 1.0 { 0 } else { p((1.0 - x - k) / (1.0 - k)) };
            format!("cmyk({}%, {}%, {}%, {}%)", f(rf), f(gf), f(bf), p(k))
        }
        _ => format!("{}{:02X}{:02X}{:02X}", if cfg.hash { "#" } else { "" }, r, g, b),
    }
}

// ───────────────────────────── kısayol ─────────────────────────────

fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0xA0..=0xA5 | 0x5B | 0x5C)
}

fn key_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn current_mods() -> u32 {
    let mut m = 0;
    if key_down(VK_MENU) {
        m |= MOD_ALT as u32;
    }
    if key_down(VK_CONTROL) {
        m |= MOD_CONTROL as u32;
    }
    if key_down(VK_SHIFT) {
        m |= MOD_SHIFT as u32;
    }
    if key_down(VK_LWIN) || key_down(VK_RWIN) {
        m |= MOD_WIN as u32;
    }
    m
}

fn key_name(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).unwrap().to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => unsafe {
            let mut sc = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) as i32;
            if matches!(vk, 0x21..=0x2E | 0x6F | 0x90) {
                sc |= 0x100; // genişletilmiş tuş
            }
            let mut buf = [0u16; 64];
            let n = GetKeyNameTextW(sc << 16, buf.as_mut_ptr(), 64);
            if n > 0 {
                String::from_utf16_lossy(&buf[..n as usize])
            } else {
                format!("0x{vk:02X}")
            }
        },
    }
}

fn hotkey_name(mods: u32, vk: u32) -> String {
    let mut s = String::new();
    for (bit, name) in [(MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift"), (MOD_WIN, "Win")] {
        if mods & bit as u32 != 0 {
            s += name;
            s += " + ";
        }
    }
    s + &key_name(vk)
}

unsafe fn send_dummy_key() {
    let mut inp: [INPUT; 2] = zeroed();
    for (i, it) in inp.iter_mut().enumerate() {
        it.r#type = INPUT_KEYBOARD;
        it.Anonymous.ki.wVk = VK_DUMMY;
        it.Anonymous.ki.dwFlags = if i == 1 { KEYEVENTF_KEYUP } else { 0 };
    }
    SendInput(2, inp.as_ptr(), size_of::<INPUT>() as i32);
}

/// Kısayolu uygular: önce RegisterHotKey, olmazsa düşük seviye klavye kancası.
unsafe fn apply_hotkey(mods: u32, vk: u32) {
    let main = MAIN_HWND.load(SeqCst);
    UnregisterHotKey(main, HOTKEY_ID);
    HK_VK.store(vk, SeqCst);
    HK_MODS.store(mods, SeqCst);
    if FORCE_HOOK.load(SeqCst) || RegisterHotKey(main, HOTKEY_ID, mods | MOD_NOREPEAT as u32, vk) == 0 {
        KB_ALWAYS.store(true, SeqCst);
        hook(&KB_HOOK, WH_KEYBOARD_LL, Some(kb_proc));
    } else {
        KB_ALWAYS.store(false, SeqCst);
        release_kb_hook();
    }
}

unsafe fn release_kb_hook() {
    if !KB_ALWAYS.load(SeqCst) && !VISIBLE.load(SeqCst) && !CAPTURING.load(SeqCst) {
        unhook(&KB_HOOK);
    }
}

// ───────────────────────────── çizim kaynakları ─────────────────────────────

struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
}

impl Dib {
    unsafe fn new(w: i32, h: i32) -> Dib {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        ReleaseDC(null_mut(), screen);
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB as _;
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(dc, bmp);
        Dib { dc, bmp, old, bits: bits as *mut u8 }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

struct Gfx {
    dpi: u32,
    s: f32,
    z: i32,
    d: i32,
    bw: i32,
    sw: i32,
    m: i32,
    ox: i32,  // büyüteç kutusunun yatay kayması
    px0: i32, // panel sol
    pw: i32,  // panel genişliği
    py0: i32,
    ph: i32,
    w: i32,
    h: i32,
    out: Dib,
    src: Dib,
    alpha: Vec<u8>,
    font_hex: HFONT,
    font_msg: HFONT,
}

unsafe fn make_font(px: i32, weight: i32) -> HFONT {
    let face = wide("Segoe UI");
    CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, 1 as _, 0 as _, 0 as _, 5 as _, 0 as _, face.as_ptr())
}

impl Gfx {
    unsafe fn new(dpi: u32) -> Gfx {
        let s = dpi as f32 / 96.0;
        let r = |v: f32| (v * s).round().max(1.0) as i32;
        let z = r(10.0).max(6);
        let d = GRID * z;
        let bw = r(1.5);
        let sw = r(6.0);
        let m = bw + sw;
        let gap = r(6.0);
        let ph = r(34.0);
        let pw = d + r(56.0);
        let w = (d + 2 * m).max(pw + 2 * sw);
        let ox = (w - (d + 2 * m)) / 2;
        let px0 = (w - pw) / 2;
        let py0 = m + d + bw + gap;
        let h = py0 + ph + sw;
        Gfx {
            dpi,
            s,
            z,
            d,
            bw,
            sw,
            m,
            ox,
            px0,
            pw,
            py0,
            ph,
            w,
            h,
            out: Dib::new(w, h),
            src: Dib::new(GRID, GRID),
            alpha: vec![0; (w * h) as usize],
            font_hex: make_font(r(16.0), 600),
            font_msg: make_font(r(13.5), 600),
        }
    }
}

impl Drop for Gfx {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.font_hex);
            DeleteObject(self.font_msg);
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
enum State {
    Idle,
    Picking,
    Copied,
}

struct App {
    state: State,
    mag: HWND,
    gfx: Option<Gfx>,
    color: (u8, u8, u8),
    pos: POINT,
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App {
        state: State::Idle,
        mag: null_mut(),
        gfx: None,
        color: (0, 0, 0),
        pos: POINT { x: 0, y: 0 },
    });
}

#[inline]
fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

#[inline]
fn lerp3(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
}

unsafe fn draw(g: &mut Gfx, state: State, color: (u8, u8, u8), label: &str) {
    let (w, h) = (g.w, g.h);
    let n = (w * h) as usize;
    let bits = std::slice::from_raw_parts_mut(g.out.bits, n * 4);
    let src = std::slice::from_raw_parts(g.src.bits as *const u8, (GRID * GRID * 4) as usize);
    bits.fill(0);
    g.alpha.fill(0);

    let (z, d, m, ox, bw, sw) = (g.z, g.d, g.m, g.ox, g.bw as f32, g.sw as f32);
    let alpha = &mut g.alpha;
    let mut put = |x: i32, y: i32, c: (f32, f32, f32), a: f32| {
        if x < 0 || y < 0 || x >= w || y >= h {
            return;
        }
        let i = (y * w + x) as usize;
        bits[i * 4] = c.2.clamp(0.0, 255.0) as u8;
        bits[i * 4 + 1] = c.1.clamp(0.0, 255.0) as u8;
        bits[i * 4 + 2] = c.0.clamp(0.0, 255.0) as u8;
        alpha[i] = (a * 255.0).round() as u8;
    };

    // ── yuvarlak büyüteç ──
    let ring = (250.0, 250.0, 250.0);
    let r_img = d as f32 / 2.0;
    let ro = r_img + bw;
    let c = m as f32 + d as f32 / 2.0;
    let t = (g.s.round() as i32).max(1);
    let c0 = GRID / 2;
    let (bx0, bx1) = (m + c0 * z - t, m + (c0 + 1) * z + t);
    for y in 0..(d + 2 * m) {
        for x in 0..(d + 2 * m) {
            let fx = x as f32 + 0.5 - c;
            let fy = y as f32 + 0.5 - c;
            let dist = (fx * fx + fy * fy).sqrt();
            if dist > ro + sw {
                continue;
            }
            let body = clamp01(ro - dist + 0.5);
            let shadow = 0.32 * clamp01(1.0 - (dist - ro) / sw) * if dist > ro - 1.0 { 1.0 } else { 0.0 };
            let a = body + shadow * (1.0 - body);
            if a <= 0.0 {
                continue;
            }
            let mut col = ring;
            if dist < r_img + 1.0 {
                let ix = (x - m).div_euclid(z).clamp(0, GRID - 1);
                let iy = (y - m).div_euclid(z).clamp(0, GRID - 1);
                let si = ((iy * GRID + ix) * 4) as usize;
                let mut img = (src[si + 2] as f32, src[si + 1] as f32, src[si] as f32);
                if z >= 6 && ((x - m).rem_euclid(z) == 0 || (y - m).rem_euclid(z) == 0) {
                    img = lerp3(img, (128.0, 128.0, 128.0), 0.22);
                }
                if x >= bx0 && x < bx1 && y >= bx0 && y < bx1 {
                    let e = (x - bx0).min(bx1 - 1 - x).min(y - bx0).min(bx1 - 1 - y);
                    if e < t {
                        img = (0.0, 0.0, 0.0);
                    } else if e < 2 * t {
                        img = (255.0, 255.0, 255.0);
                    }
                }
                col = lerp3(img, ring, clamp01(dist - r_img + 0.5));
            }
            let k = body / a;
            put(x + ox, y, (col.0 * k, col.1 * k, col.2 * k), a);
        }
    }

    // ── alt panel ──
    let (px0, px1, py0, py1) = (g.px0, g.px0 + g.pw, g.py0, g.py0 + g.ph);
    let rr = (8.0 * g.s).round();
    let (pcx, pcy) = ((px0 + px1) as f32 / 2.0, (py0 + py1) as f32 / 2.0);
    let (hw, hh) = ((px1 - px0) as f32 / 2.0, (py1 - py0) as f32 / 2.0);
    let panel = (30.0, 30.0, 32.0);
    for y in (py0 - g.sw).max(0)..(py1 + g.sw).min(h) {
        for x in (px0 - g.sw).max(0)..(px1 + g.sw).min(w) {
            let qx = (x as f32 + 0.5 - pcx).abs() - (hw - rr);
            let qy = (y as f32 + 0.5 - pcy).abs() - (hh - rr);
            let sdf = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rr;
            let body = clamp01(0.5 - sdf);
            let shadow = 0.32 * clamp01(1.0 - sdf / sw) * if sdf > -1.0 { 1.0 } else { 0.0 };
            let a = body + shadow * (1.0 - body);
            if a > 0.0 {
                let k = body / a;
                put(x, y, (panel.0 * k, panel.1 * k, panel.2 * k), a);
            }
        }
    }

    let pad = (7.0 * g.s).round() as i32;
    let ss = g.ph - 2 * pad;
    let (sx0, sy0) = (px0 + pad, py0 + pad);
    let dc = g.out.dc;
    SetBkMode(dc, TRANSPARENT as _);

    let fmt = DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
    if state == State::Copied {
        let mut txt = wide(L().copied);
        SelectObject(dc, g.font_msg);
        SetTextColor(dc, 0x00D2D2D2);
        let mut rc = RECT { left: px0, top: py0, right: px1, bottom: py1 };
        DrawTextW(dc, txt.as_mut_ptr(), -1, &mut rc, fmt);
    } else {
        let cf = (color.0 as f32, color.1 as f32, color.2 as f32);
        for y in sy0..sy0 + ss {
            for x in sx0..sx0 + ss {
                let edge = x == sx0 || y == sy0 || x == sx0 + ss - 1 || y == sy0 + ss - 1;
                put(x, y, if edge { (140.0, 140.0, 145.0) } else { cf }, 1.0);
            }
        }
        let mut txt = wide(label);
        SelectObject(dc, if label.len() <= 8 { g.font_hex } else { g.font_msg });
        SetTextColor(dc, 0x00F5F5F5);
        let mut rc = RECT { left: sx0 + ss + pad / 2, top: py0, right: px1 - pad / 2, bottom: py1 };
        DrawTextW(dc, txt.as_mut_ptr(), -1, &mut rc, fmt);
    }
    GdiFlush();

    for i in 0..n {
        let a = g.alpha[i] as u32;
        let p = &mut bits[i * 4..i * 4 + 4];
        p[0] = ((p[0] as u32 * a + 127) / 255) as u8;
        p[1] = ((p[1] as u32 * a + 127) / 255) as u8;
        p[2] = ((p[2] as u32 * a + 127) / 255) as u8;
        p[3] = a as u8;
    }
}

unsafe fn monitor_dpi(mon: HMONITOR) -> u32 {
    let (mut dx, mut dy) = (96u32, 96u32);
    GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    dx
}

unsafe fn render(app: &mut App, capture: bool) {
    if capture {
        GetCursorPos(&mut app.pos);
    }
    let pt = app.pos;
    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let dpi = monitor_dpi(mon);
    if app.gfx.as_ref().map(|g| g.dpi) != Some(dpi) {
        app.gfx = None;
        app.gfx = Some(Gfx::new(dpi));
    }
    let g = app.gfx.as_mut().unwrap();

    if capture {
        let screen = GetDC(null_mut());
        BitBlt(g.src.dc, 0, 0, GRID, GRID, screen, pt.x - GRID / 2, pt.y - GRID / 2, SRCCOPY | CAPTUREBLT);
        ReleaseDC(null_mut(), screen);
        GdiFlush();
        let i = (((GRID / 2) * GRID + GRID / 2) * 4) as usize;
        let p = std::slice::from_raw_parts(g.src.bits, i + 4);
        app.color = (p[i + 2], p[i + 1], p[i]);
    }

    // ekranda HEX her zaman # ile; panoya kopyalanan ayara bağlı
    let mut shown = cfg();
    shown.hash = true;
    let label = format_color(app.color, &shown);
    draw(g, app.state, app.color, &label);

    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(mon, &mut mi);
    let wa = mi.rcWork;
    let off = (22.0 * g.s).round() as i32;
    let mut x = pt.x + off;
    if x + g.w > wa.right {
        x = pt.x - off - g.w;
    }
    let mut y = pt.y + off;
    if y + g.h > wa.bottom {
        y = pt.y - off - g.h;
    }
    x = x.max(wa.left);
    y = y.max(wa.top);

    let dst = POINT { x, y };
    let size = SIZE { cx: g.w, cy: g.h };
    let zero = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    UpdateLayeredWindow(app.mag, null_mut(), &dst, &size, g.out.dc, &zero, 0, &blend, ULW_ALPHA);
}

// ───────────────────────────── kancalar ─────────────────────────────

unsafe extern "system" fn kb_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = &*(lp as *const KBDLLHOOKSTRUCT);
        let msg = wp as u32;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        let vk = k.vkCode;

        // ayarlarda kısayol yakalama
        if CAPTURING.load(SeqCst) && !is_modifier(vk) && vk != VK_DUMMY as u32 {
            if down {
                let mods = current_mods();
                post_wl(WM_APP_CAPTURE, vk as usize, mods as isize);
                if mods & (MOD_WIN | MOD_ALT) as u32 != 0 {
                    send_dummy_key();
                }
            }
            return 1;
        }

        if KB_ALWAYS.load(SeqCst) && vk == HK_VK.load(SeqCst) {
            if down && current_mods() == HK_MODS.load(SeqCst) {
                if !SWALLOW_KEY.swap(true, SeqCst) {
                    post(WM_APP_TOGGLE);
                    send_dummy_key();
                }
                return 1;
            }
            if up && SWALLOW_KEY.swap(false, SeqCst) {
                return 1;
            }
        }
        if vk == VK_ESCAPE as u32 && VISIBLE.load(SeqCst) {
            if down {
                post(WM_APP_CANCEL);
            }
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        match wp as u32 {
            WM_MOUSEMOVE => {
                if PICKING.load(SeqCst) && !MOVE_PENDING.swap(true, SeqCst) {
                    post(WM_APP_MOVE);
                }
            }
            WM_LBUTTONDOWN if PICKING.load(SeqCst) => {
                SWALLOW_LUP.store(true, SeqCst);
                post(WM_APP_PICK);
                return 1;
            }
            WM_RBUTTONDOWN if PICKING.load(SeqCst) => {
                SWALLOW_RUP.store(true, SeqCst);
                post(WM_APP_SETTINGS);
                return 1;
            }
            WM_LBUTTONUP if SWALLOW_LUP.swap(false, SeqCst) => {
                post(WM_APP_MOUSE_RELEASED);
                return 1;
            }
            WM_RBUTTONUP if SWALLOW_RUP.swap(false, SeqCst) => {
                post(WM_APP_MOUSE_RELEASED);
                return 1;
            }
            _ => {}
        }
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

unsafe fn hook(slot: &AtomicPtr<c_void>, id: WINDOWS_HOOK_ID, f: HOOKPROC) {
    if slot.load(SeqCst).is_null() {
        let h = SetWindowsHookExW(id, f, GetModuleHandleW(null()), 0);
        slot.store(h, SeqCst);
    }
}

unsafe fn unhook(slot: &AtomicPtr<c_void>) {
    let h = slot.swap(null_mut(), SeqCst);
    if !h.is_null() {
        UnhookWindowsHookEx(h);
    }
}

// ───────────────────────────── yardımcılar ─────────────────────────────

fn set_eco(on: bool) {
    unsafe {
        let st = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        };
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            &st as *const _ as *const c_void,
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
    }
}

fn trim_memory() {
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

fn copy_to_clipboard(text: &str) -> bool {
    unsafe {
        let data = wide(text);
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(MAIN_HWND.load(SeqCst)) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        if !opened {
            return false;
        }
        EmptyClipboard();
        let bytes = data.len() * 2;
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        let mut ok = false;
        if !mem.is_null() {
            let p = GlobalLock(mem) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
                GlobalUnlock(mem);
                ok = !SetClipboardData(13 /* CF_UNICODETEXT */, mem).is_null();
            }
            if !ok {
                GlobalFree(mem);
            }
        }
        CloseClipboard();
        ok
    }
}

fn exe_path() -> String {
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn register_autostart() {
    let value = wide(&format!("\"{}\"", exe_path()));
    let (key, name) = (wide(RUN_KEY), wide(APP_NAME));
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            value.as_ptr() as *const c_void,
            (value.len() * 2) as u32,
        );
    }
}

fn unregister_autostart() {
    let (key, name) = (wide(RUN_KEY), wide(APP_NAME));
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
}

fn find_running_instance() -> HWND {
    let cls = wide(MAIN_CLASS);
    unsafe { FindWindowExW(HWND_MESSAGE, null_mut(), cls.as_ptr(), null()) }
}

// ───────────────────────────── seçici durumları ─────────────────────────────

unsafe fn start_pick(app: &mut App) {
    let main = MAIN_HWND.load(SeqCst);
    set_eco(false);
    hook(&KB_HOOK, WH_KEYBOARD_LL, Some(kb_proc));
    hook(&MOUSE_HOOK, WH_MOUSE_LL, Some(mouse_proc));
    app.state = State::Picking;
    PICKING.store(true, SeqCst);
    VISIBLE.store(true, SeqCst);
    render(app, true);
    SetWindowPos(app.mag, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    SetTimer(main, TIMER_REFRESH, REFRESH_MS, None);
}

unsafe fn finish(app: &mut App) {
    let main = MAIN_HWND.load(SeqCst);
    KillTimer(main, TIMER_REFRESH);
    KillTimer(main, TIMER_HIDE);
    PICKING.store(false, SeqCst);
    VISIBLE.store(false, SeqCst);
    ShowWindow(app.mag, SW_HIDE);
    app.state = State::Idle;
    app.gfx = None;
    release_kb_hook();
    if !SWALLOW_LUP.load(SeqCst) && !SWALLOW_RUP.load(SeqCst) {
        unhook(&MOUSE_HOOK);
    }
    if SETTINGS_HWND.load(SeqCst).is_null() {
        set_eco(true);
        trim_memory();
    }
}

unsafe fn pick(app: &mut App) {
    let main = MAIN_HWND.load(SeqCst);
    render(app, true);
    PICKING.store(false, SeqCst);
    KillTimer(main, TIMER_REFRESH);
    copy_to_clipboard(&format_color(app.color, &cfg()));
    app.state = State::Copied;
    render(app, false);
    SetTimer(main, TIMER_HIDE, COPIED_MS, None);
}

// ───────────────────────────── ayarlar penceresi ─────────────────────────────

thread_local! {
    static SET_FONT: RefCell<HFONT> = const { RefCell::new(null_mut()) };
}

unsafe fn ctl(parent: HWND, id: i32) -> HWND {
    GetDlgItem(parent, id)
}

unsafe fn set_text(h: HWND, s: &str) {
    let w = wide(s);
    SetWindowTextW(h, w.as_ptr());
}

unsafe fn is_checked(h: HWND) -> bool {
    SendMessageW(h, BM_GETCHECK, 0, 0) == 1
}

unsafe fn stop_capture(sw: HWND) {
    CAPTURING.store(false, SeqCst);
    release_kb_hook();
    if !sw.is_null() {
        let c = cfg();
        set_text(ctl(sw, ID_HOTKEY), &hotkey_name(c.mods, c.vk));
    }
}

unsafe fn open_settings() {
    let existing = SETTINGS_HWND.load(SeqCst);
    dbg_log(&format!("open_settings existing={existing:?}"));
    if !existing.is_null() {
        ShowWindow(existing, SW_RESTORE);
        send_dummy_key();
        SetForegroundWindow(existing);
        return;
    }
    set_eco(false);
    static COMCTL: AtomicBool = AtomicBool::new(false);
    if !COMCTL.swap(true, SeqCst) {
        let n = wide("comctl32.dll"); // manifest ile v6 (modern görünüm) yüklenir
        LoadLibraryW(n.as_ptr());
    }

    let hinst = GetModuleHandleW(null());
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let s = monitor_dpi(mon) as f32 / 96.0;
    let sc = |v: i32| (v as f32 * s).round() as i32;

    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let ex = WS_EX_CONTROLPARENT;
    let mut rc = RECT { left: 0, top: 0, right: sc(400), bottom: sc(302) };
    AdjustWindowRectExForDpi(&mut rc, style, 0, ex, (s * 96.0) as u32);
    let (ww, wh) = (rc.right - rc.left, rc.bottom - rc.top);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(mon, &mut mi);
    let wa = mi.rcWork;
    let x = wa.left + (wa.right - wa.left - ww) / 2;
    let y = wa.top + (wa.bottom - wa.top - wh) / 2;

    let cls = wide(SET_CLASS);
    let title = wide(L().title);
    let hwnd = CreateWindowExW(ex, cls.as_ptr(), title.as_ptr(), style, x, y, ww, wh, null_mut(), null_mut(), hinst, null());
    dbg_log(&format!("created {hwnd:?} err={}", GetLastError()));
    SETTINGS_HWND.store(hwnd, SeqCst);

    let font = make_font(sc(15), 400);
    SET_FONT.with(|f| *f.borrow_mut() = font);
    let c = cfg();

    let mk = |class: &str, text: &str, st: u32, id: i32, x: i32, y: i32, w: i32, h: i32| -> HWND {
        let (cw, tw) = (wide(class), wide(text));
        let hc = CreateWindowExW(
            0, cw.as_ptr(), tw.as_ptr(), WS_CHILD | WS_VISIBLE | st,
            sc(x), sc(y), sc(w), sc(h), hwnd, id as isize as HMENU, hinst, null(),
        );
        SendMessageW(hc, WM_SETFONT, font as usize, 1);
        hc
    };

    mk("STATIC", L().hotkey, 0, 0, 20, 24, 110, 20);
    mk("BUTTON", &hotkey_name(c.mods, c.vk), WS_TABSTOP | BS_PUSHBUTTON as u32, ID_HOTKEY, 140, 18, 240, 30);
    mk("STATIC", L().hint, 0, ID_HINT, 140, 54, 240, 44);

    mk("STATIC", L().format, 0, 0, 20, 110, 120, 20);
    let combo = mk("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, ID_FORMAT, 140, 106, 240, 200);
    for f in FORMATS {
        let w = wide(f);
        SendMessageW(combo, CB_ADDSTRING, 0, w.as_ptr() as isize);
    }
    SendMessageW(combo, CB_SETCURSEL, c.format, 0);

    let hash = mk("BUTTON", L().hash, WS_TABSTOP | BS_AUTOCHECKBOX as u32, ID_HASH, 140, 144, 250, 24);
    SendMessageW(hash, BM_SETCHECK, if c.hash { 1 } else { 0 }, 0);
    EnableWindow(hash, (c.format == 0) as i32);

    let auto = mk("BUTTON", L().autostart, WS_TABSTOP | BS_AUTOCHECKBOX as u32, ID_AUTOSTART, 140, 174, 250, 24);
    SendMessageW(auto, BM_SETCHECK, if c.autostart { 1 } else { 0 }, 0);

    mk("STATIC", L().language, 0, 0, 20, 214, 120, 20);
    let lc = mk("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, ID_LANG, 140, 210, 240, 220);
    for name in std::iter::once(L().auto).chain(lang::NAMES) {
        let w = wide(name);
        SendMessageW(lc, CB_ADDSTRING, 0, w.as_ptr() as isize);
    }
    SendMessageW(lc, CB_SETCURSEL, c.lang, 0);

    mk("BUTTON", L().exit, WS_TABSTOP | BS_PUSHBUTTON as u32, ID_EXIT, 20, 256, 150, 30);
    mk("BUTTON", L().close, WS_TABSTOP | BS_DEFPUSHBUTTON as u32, ID_CLOSE, 280, 256, 100, 30);

    ShowWindow(hwnd, SW_SHOW);
    send_dummy_key(); // ön plana gelme izni
    SetForegroundWindow(hwnd);
}

fn dbg_log(s: &str) {
    if std::env::var_os("COLORHEX_DEBUG").is_some() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(std::env::temp_dir().join("colorhex.log")) {
            let _ = writeln!(f, "{s}");
        }
    }
}

unsafe extern "system" fn settings_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wp & 0xFFFF) as i32;
            let notify = ((wp >> 16) & 0xFFFF) as u32;
            dbg_log(&format!("WM_COMMAND id={id} notify={notify}"));
            match id {
                ID_HOTKEY if notify == BN_CLICKED as u32 => {
                    if CAPTURING.load(SeqCst) {
                        stop_capture(hwnd);
                    } else {
                        CAPTURING.store(true, SeqCst);
                        hook(&KB_HOOK, WH_KEYBOARD_LL, Some(kb_proc));
                        set_text(ctl(hwnd, ID_HOTKEY), L().press_keys);
                        set_text(ctl(hwnd, ID_HINT), L().capture_hint);
                    }
                }
                ID_FORMAT if notify == CBN_SELCHANGE as u32 => {
                    let sel = SendMessageW(ctl(hwnd, ID_FORMAT), CB_GETCURSEL, 0, 0);
                    if sel >= 0 {
                        set_cfg(|c| c.format = sel as usize);
                        EnableWindow(ctl(hwnd, ID_HASH), (sel == 0) as i32);
                    }
                }
                ID_HASH => {
                    let v = is_checked(ctl(hwnd, ID_HASH));
                    set_cfg(|c| c.hash = v);
                }
                ID_LANG if notify == CBN_SELCHANGE as u32 => {
                    let sel = SendMessageW(ctl(hwnd, ID_LANG), CB_GETCURSEL, 0, 0);
                    if sel >= 0 {
                        set_cfg(|c| c.lang = sel as usize);
                        LANG_SEL.store(sel as usize, SeqCst);
                        // pencereyi yeni dille yeniden aç
                        PostMessageW(MAIN_HWND.load(SeqCst), WM_APP_SETTINGS, 1, 0);
                        DestroyWindow(hwnd);
                    }
                }
                ID_AUTOSTART => {
                    let v = is_checked(ctl(hwnd, ID_AUTOSTART));
                    set_cfg(|c| c.autostart = v);
                    if v {
                        register_autostart()
                    } else {
                        unregister_autostart()
                    }
                }
                ID_CLOSE | 2 /* IDCANCEL (Esc) */ => {
                    DestroyWindow(hwnd);
                }
                ID_EXIT => {
                    DestroyWindow(hwnd);
                    post(WM_CLOSE);
                }
                _ => {}
            }
            0
        }
        WM_CTLCOLORSTATIC => {
            SetBkMode(wp as HDC, TRANSPARENT as _);
            GetSysColorBrush(COLOR_WINDOW) as LRESULT
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            dbg_log("settings WM_DESTROY");
            SETTINGS_HWND.store(null_mut(), SeqCst);
            stop_capture(null_mut());
            SET_FONT.with(|f| DeleteObject(std::mem::replace(&mut *f.borrow_mut(), null_mut())));
            set_eco(true);
            trim_memory();
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn on_captured(vk: u32, mods: u32) {
    let sw = SETTINGS_HWND.load(SeqCst);
    if !CAPTURING.load(SeqCst) || sw.is_null() {
        return;
    }
    if mods == 0 {
        set_text(ctl(sw, ID_HINT), L().need_two);
        return;
    }
    set_cfg(|c| {
        c.mods = mods;
        c.vk = vk;
    });
    CAPTURING.store(false, SeqCst);
    apply_hotkey(mods, vk);
    let note = if KB_ALWAYS.load(SeqCst) { L().saved_hook } else { L().saved };
    set_text(ctl(sw, ID_HINT), note);
    set_text(ctl(sw, ID_HOTKEY), &hotkey_name(mods, vk));
}

// ───────────────────────────── ana pencere ─────────────────────────────

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let with_app = |f: &dyn Fn(&mut App)| APP.with(|a| f(&mut a.borrow_mut()));
    match msg {
        WM_HOTKEY if wp as i32 == HOTKEY_ID => post(WM_APP_TOGGLE),
        WM_APP_TOGGLE => {
            if CAPTURING.load(SeqCst) {
                return 0;
            }
            with_app(&|app| if app.state == State::Idle { start_pick(app) } else { finish(app) })
        }
        WM_APP_MOVE => {
            MOVE_PENDING.store(false, SeqCst);
            with_app(&|app| {
                if app.state == State::Picking {
                    render(app, true)
                }
            })
        }
        WM_APP_PICK => with_app(&|app| {
            if app.state == State::Picking {
                pick(app)
            }
        }),
        WM_APP_CANCEL => with_app(&|app| {
            if app.state != State::Idle {
                finish(app)
            }
        }),
        WM_APP_SETTINGS => {
            with_app(&|app| {
                if app.state != State::Idle {
                    finish(app)
                }
            });
            open_settings();
        }
        WM_APP_CAPTURE => on_captured(wp as u32, lp as u32),
        WM_APP_MOUSE_RELEASED => with_app(&|app| {
            if app.state == State::Idle && !SWALLOW_LUP.load(SeqCst) && !SWALLOW_RUP.load(SeqCst) {
                unhook(&MOUSE_HOOK);
            }
        }),
        WM_TIMER => with_app(&|app| match wp {
            TIMER_REFRESH if app.state == State::Picking => render(app, true),
            TIMER_HIDE => finish(app),
            _ => {}
        }),
        WM_CLOSE => {
            let sw = SETTINGS_HWND.load(SeqCst);
            if !sw.is_null() {
                DestroyWindow(sw);
            }
            DestroyWindow(hwnd);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

unsafe extern "system" fn mag_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as LRESULT;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

// ───────────────────────────── giriş ─────────────────────────────

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a.eq_ignore_ascii_case(f));

    unsafe {
        if has("--quit") || has("--uninstall") {
            if has("--uninstall") {
                unregister_autostart();
            }
            let h = find_running_instance();
            if !h.is_null() {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
            return;
        }

        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let mutex_name = wide("Local\\ColorHexRust.SingleInstance");
        let _mutex = CreateMutexW(null(), 0, mutex_name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // zaten çalışıyor → ayarlarını aç
            let h = find_running_instance();
            if !h.is_null() {
                let mut pid = 0u32;
                GetWindowThreadProcessId(h, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(h, WM_APP_SETTINGS, 0, 0);
            }
            return;
        }

        let c = load_config();
        CFG.with(|x| *x.borrow_mut() = c);
        LANG_SEL.store(c.lang, SeqCst);
        if !has("--no-autostart") {
            if c.autostart {
                register_autostart();
            } else {
                unregister_autostart();
            }
        }

        let hinst = GetModuleHandleW(null());
        let main_cls = wide(MAIN_CLASS);
        let mag_cls = wide(MAG_CLASS);
        let set_cls = wide(SET_CLASS);

        let mut wc: WNDCLASSW = zeroed();
        wc.hInstance = hinst;
        wc.lpfnWndProc = Some(main_proc);
        wc.lpszClassName = main_cls.as_ptr();
        RegisterClassW(&wc);
        wc.lpfnWndProc = Some(mag_proc);
        wc.lpszClassName = mag_cls.as_ptr();
        RegisterClassW(&wc);
        wc.lpfnWndProc = Some(settings_proc);
        wc.lpszClassName = set_cls.as_ptr();
        wc.hIcon = LoadIconW(hinst, 1 as _);
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hbrBackground = GetSysColorBrush(COLOR_WINDOW);
        RegisterClassW(&wc);

        let empty = wide("");
        let main = CreateWindowExW(0, main_cls.as_ptr(), empty.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), hinst, null());
        MAIN_HWND.store(main, SeqCst);

        let mag = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            mag_cls.as_ptr(),
            empty.as_ptr(),
            WS_POPUP,
            0, 0, 1, 1,
            null_mut(), null_mut(), hinst, null(),
        );
        if std::env::var_os("COLORHEX_CAPTURE_VISIBLE").is_none() {
            SetWindowDisplayAffinity(mag, WDA_EXCLUDEFROMCAPTURE);
        }
        APP.with(|a| a.borrow_mut().mag = mag);

        FORCE_HOOK.store(has("--hook"), SeqCst);
        apply_hotkey(c.mods, c.vk);

        if has("--settings") {
            open_settings();
        } else {
            set_eco(true);
            trim_memory();
        }

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let sw = SETTINGS_HWND.load(SeqCst);
            if !sw.is_null() && IsDialogMessageW(sw, &msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        UnregisterHotKey(main, HOTKEY_ID);
        unhook(&KB_HOOK);
        unhook(&MOUSE_HOOK);
    }
}
