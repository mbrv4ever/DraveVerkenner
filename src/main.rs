// DraveVerkenner 1.1 - snelle verkenner met voorbeeldscherm (Roger & Claudio, Dravenlock, in Rust)
// Algemene versie (01-12-2026): werkt op elke Windows-pc, zonder vaste paden.
// Kijken, zoeken, openen en ordenen. Verwijderen gaat ALTIJD naar de Prullenbak; overschrijven alleen na een vraag.
#![windows_subsystem = "windows"]

use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

const ACHTER: egui::Color32 = egui::Color32::from_rgb(0x16, 0x13, 0x1f);
const VAK: egui::Color32 = egui::Color32::from_rgb(0x22, 0x1d, 0x31);
const VAK2: egui::Color32 = egui::Color32::from_rgb(0x2c, 0x25, 0x40);
const RAND: egui::Color32 = egui::Color32::from_rgb(0x4a, 0x3d, 0x66);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(0xb5, 0x9c, 0xff);
const TEKST: egui::Color32 = egui::Color32::from_rgb(0xf1, 0xee, 0xfa);
const ZACHT: egui::Color32 = egui::Color32::from_rgb(0x9d, 0x96, 0xb5);
const MAX_ZOEK: usize = 500;
const MAX_TEKST: usize = 64 * 1024;

fn nl() -> bool {
    sys_locale::get_locale().unwrap_or_default().to_lowercase().starts_with("nl")
}
fn t(nl_: &'static str, en: &'static str) -> &'static str {
    if nl() { nl_ } else { en }
}

const VERSIE: &str = "1.1";
const DONEER: &str = "https://paypal.me/roger076";
const MAIL: &str = "service@dravenlock.nl";

// ---------- Windows: bekende mappen en schijven (geen vaste paden) ----------
#[cfg(windows)]
mod win {
    use std::path::PathBuf;
    #[repr(C)] pub struct Guid(u32, u16, u16, [u8; 8]);
    #[link(name = "shell32")] extern "system" {
        fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: *mut std::ffi::c_void, pad: *mut *mut u16) -> i32;
    }
    #[link(name = "ole32")] extern "system" { fn CoTaskMemFree(p: *mut std::ffi::c_void); }
    #[link(name = "kernel32")] extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(wortel: *const u16) -> u32;
        fn GetVolumeInformationW(wortel: *const u16, naam: *mut u16, naam_len: u32, sn: *mut u32, max: *mut u32, vl: *mut u32, fs: *mut u16, fs_len: u32) -> i32;
    }
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
    pub const BUREAUBLAD: Guid = Guid(0xB4BFCC3A, 0xDB2C, 0x424C, [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41]);
    pub const DOCUMENTEN: Guid = Guid(0xFDD39AD0, 0x238F, 0x46AF, [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7]);
    pub const DOWNLOADS: Guid = Guid(0x374DE290, 0x123F, 0x4565, [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B]);
    pub const AFBEELDINGEN: Guid = Guid(0x33E28130, 0x4E1E, 0x4676, [0x83, 0x5A, 0x98, 0x39, 0x5C, 0x3B, 0xC3, 0xBB]);
    pub const MUZIEK: Guid = Guid(0x4BD8D571, 0x6D19, 0x48D3, [0xBE, 0x97, 0x42, 0x22, 0x20, 0x08, 0x0E, 0x43]);
    pub const VIDEOS: Guid = Guid(0x18989B1D, 0x99B5, 0x455B, [0x84, 0x1C, 0xAB, 0x7C, 0x74, 0xE4, 0xDD, 0xFC]);
    pub const PERSOONLIJK: Guid = Guid(0x5E6C858F, 0x0E22, 0x4760, [0x9A, 0xFE, 0xEA, 0x33, 0x17, 0xB6, 0x71, 0x73]);
    pub fn map(id: &Guid) -> Option<PathBuf> {
        unsafe {
            let mut p: *mut u16 = std::ptr::null_mut();
            let r = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p);
            if r != 0 || p.is_null() { if !p.is_null() { CoTaskMemFree(p as _); } return None; }
            let mut n = 0; while *p.add(n) != 0 { n += 1; }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            CoTaskMemFree(p as _);
            Some(PathBuf::from(s))
        }
    }
    // (letter, soort, naam): soort 2 = verwisselbaar (USB), 3 = vaste schijf, 4 = netwerk, 5 = cd/dvd
    pub fn schijven() -> Vec<(char, u32, String)> {
        let mut v = Vec::new();
        let masker = unsafe { GetLogicalDrives() };
        for i in 0..26u32 {
            if masker & (1 << i) == 0 { continue; }
            let l = (b'A' + i as u8) as char;
            let wortel = w(&format!("{}:\\", l));
            let soort = unsafe { GetDriveTypeW(wortel.as_ptr()) };
            if soort < 2 { continue; }
            let mut naam = String::new();
            if soort == 3 || (soort == 2 && l > 'B') {
                let mut buf = [0u16; 261];
                let ok = unsafe { GetVolumeInformationW(wortel.as_ptr(), buf.as_mut_ptr(), 261, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0) };
                if ok == 0 && soort == 2 { continue; } // lege kaartlezer of geen stick erin
                let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
                naam = String::from_utf16_lossy(&buf[..n]);
            }
            v.push((l, soort, naam));
        }
        v
    }

    // ---------- 1.1: register (lijst "Nieuw" zoals Windows), klembord met bestanden, Eigenschappen ----------
    #[link(name = "advapi32")] extern "system" {
        fn RegGetValueW(k: isize, sub: *const u16, val: *const u16, flags: u32, typ: *mut u32, data: *mut u8, len: *mut u32) -> i32;
        fn RegOpenKeyExW(k: isize, sub: *const u16, opt: u32, sam: u32, uit: *mut isize) -> i32;
        fn RegCloseKey(k: isize) -> i32;
    }
    #[link(name = "shlwapi")] extern "system" { fn SHLoadIndirectString(bron: *const u16, uit: *mut u16, n: u32, r: *mut *mut std::ffi::c_void) -> i32; }
    #[link(name = "user32")] extern "system" {
        fn OpenClipboard(h: isize) -> i32; fn CloseClipboard() -> i32; fn EmptyClipboard() -> i32;
        fn SetClipboardData(f: u32, h: isize) -> isize; fn GetClipboardData(f: u32) -> isize;
        fn IsClipboardFormatAvailable(f: u32) -> i32; fn RegisterClipboardFormatW(n: *const u16) -> u32;
        fn GetAsyncKeyState(k: i32) -> i16;
    }
    #[link(name = "kernel32")] extern "system" {
        fn GlobalAlloc(f: u32, n: usize) -> isize; fn GlobalLock(h: isize) -> *mut u8; fn GlobalUnlock(h: isize) -> i32;
        fn ExpandEnvironmentStringsW(bron: *const u16, uit: *mut u16, n: u32) -> u32;
    }
    #[repr(C)] struct ShInfo {
        cb: u32, mask: u32, hwnd: isize, verb: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32,
        inst: isize, idlist: *mut std::ffi::c_void, class: *const u16, hkey: isize, hotkey: u32, icon: isize, process: isize,
    }
    #[link(name = "shell32")] extern "system" {
        fn DragQueryFileW(h: isize, i: u32, buf: *mut u16, n: u32) -> u32;
        fn ShellExecuteExW(info: *mut ShInfo) -> i32;
    }
    pub const HKCR: isize = 0x80000000u32 as i32 as isize;
    pub const HKCU: isize = 0x80000001u32 as i32 as isize;
    fn tekst16(b: &[u8]) -> String {
        let v: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let n = v.iter().position(|&c| c == 0).unwrap_or(v.len());
        String::from_utf16_lossy(&v[..n])
    }
    pub fn uitklappen(s: &str) -> String {
        let bron = w(s); let mut buf = vec![0u16; 2048];
        let n = unsafe { ExpandEnvironmentStringsW(bron.as_ptr(), buf.as_mut_ptr(), 2048) } as usize;
        if n == 0 || n > 2048 { return s.to_string(); }
        String::from_utf16_lossy(&buf[..n.saturating_sub(1)])
    }
    // (soort, ruwe bytes); soort 1 = tekst, 2 = tekst met %VAR%, 3 = binair, 7 = lijst met teksten
    pub fn reg(k: isize, sub: &str, naam: Option<&str>) -> Option<(u32, Vec<u8>)> {
        let s = w(sub); let n = naam.map(w);
        let np = n.as_ref().map(|v| v.as_ptr()).unwrap_or(std::ptr::null());
        let (mut typ, mut len) = (0u32, 0u32);
        let vlag = 0xffff | 0x10000000; // alles, niet zelf uitklappen
        let r = unsafe { RegGetValueW(k, s.as_ptr(), np, vlag, &mut typ, std::ptr::null_mut(), &mut len) };
        if r != 0 { return None; }
        let mut buf = vec![0u8; len as usize + 4];
        let r = unsafe { RegGetValueW(k, s.as_ptr(), np, vlag, &mut typ, buf.as_mut_ptr(), &mut len) };
        if r != 0 { return None; }
        buf.truncate(len as usize);
        Some((typ, buf))
    }
    pub fn reg_tekst(k: isize, sub: &str, naam: Option<&str>) -> Option<String> {
        let (typ, b) = reg(k, sub, naam)?;
        match typ { 1 => Some(tekst16(&b)), 2 => Some(uitklappen(&tekst16(&b))), _ => None }
    }
    pub fn reg_lijst(k: isize, sub: &str, naam: &str) -> Vec<String> {
        let Some((7, b)) = reg(k, sub, Some(naam)) else { return vec![] };
        let v: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        v.split(|&c| c == 0).filter(|d| !d.is_empty()).map(String::from_utf16_lossy).collect()
    }
    pub fn sleutel(k: isize, sub: &str) -> bool {
        let s = w(sub); let mut h = 0isize;
        let r = unsafe { RegOpenKeyExW(k, s.as_ptr(), 0, 0x20019, &mut h) };
        if r == 0 { unsafe { RegCloseKey(h); } true } else { false }
    }
    pub fn indirect(s: &str) -> String {
        if !s.starts_with('@') { return s.to_string(); }
        let bron = w(s); let mut buf = vec![0u16; 512];
        let r = unsafe { SHLoadIndirectString(bron.as_ptr(), buf.as_mut_ptr(), 512, std::ptr::null_mut()) };
        if r != 0 { return String::new(); }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        String::from_utf16_lossy(&buf[..n])
    }
    fn effect_formaat() -> u32 { let n = w("Preferred DropEffect"); unsafe { RegisterClipboardFormatW(n.as_ptr()) } }
    // bestanden op het klembord van Windows zetten (dan kun je ze ook in de gewone Verkenner plakken)
    pub fn klembord_zet(paden: &[PathBuf], knippen: bool) -> bool {
        let mut tekst: Vec<u16> = Vec::new();
        for p in paden { tekst.extend(p.display().to_string().encode_utf16()); tekst.push(0); }
        tekst.push(0);
        unsafe {
            if OpenClipboard(0) == 0 { return false; }
            EmptyClipboard();
            let grootte = 20 + tekst.len() * 2;
            let h = GlobalAlloc(0x2 | 0x40, grootte);
            if h == 0 { CloseClipboard(); return false; }
            let p = GlobalLock(h);
            let kop: [u32; 5] = [20, 0, 0, 0, 1]; // DROPFILES: pFiles=20, pt=(0,0), fNC=0, fWide=1
            std::ptr::copy_nonoverlapping(kop.as_ptr() as *const u8, p, 20);
            std::ptr::copy_nonoverlapping(tekst.as_ptr() as *const u8, p.add(20), tekst.len() * 2);
            GlobalUnlock(h);
            SetClipboardData(15, h);
            let e = GlobalAlloc(0x2 | 0x40, 4);
            if e != 0 { let q = GlobalLock(e) as *mut u32; *q = if knippen { 2 } else { 5 }; GlobalUnlock(e); SetClipboardData(effect_formaat(), e); }
            CloseClipboard();
        }
        true
    }
    // (bestanden, knippen?) van het klembord van Windows
    pub fn klembord_lees() -> Option<(Vec<PathBuf>, bool)> {
        unsafe {
            if IsClipboardFormatAvailable(15) == 0 { return None; }
            if OpenClipboard(0) == 0 { return None; }
            let h = GetClipboardData(15);
            let mut v = Vec::new();
            if h != 0 {
                let n = DragQueryFileW(h, 0xFFFFFFFF, std::ptr::null_mut(), 0);
                for i in 0..n {
                    let len = DragQueryFileW(h, i, std::ptr::null_mut(), 0);
                    let mut buf = vec![0u16; len as usize + 1];
                    DragQueryFileW(h, i, buf.as_mut_ptr(), len + 1);
                    v.push(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])));
                }
            }
            let mut knip = false;
            let e = GetClipboardData(effect_formaat());
            if e != 0 { let q = GlobalLock(e) as *const u32; if !q.is_null() { knip = *q & 2 != 0 && *q & 1 == 0; GlobalUnlock(e); } }
            CloseClipboard();
            if v.is_empty() { None } else { Some((v, knip)) }
        }
    }
    pub fn klembord_leeg() { unsafe { if OpenClipboard(0) != 0 { EmptyClipboard(); CloseClipboard(); } } }
    pub fn toets(vk: i32) -> bool { unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 } }
    // het venster Eigenschappen van Windows
    pub fn eigenschappen(p: &std::path::Path) {
        let werk = w("properties"); let f = w(&p.display().to_string());
        let mut i = ShInfo { cb: std::mem::size_of::<ShInfo>() as u32, mask: 0x0000000C, hwnd: 0, verb: werk.as_ptr(), file: f.as_ptr(),
            params: std::ptr::null(), dir: std::ptr::null(), show: 1, inst: 0, idlist: std::ptr::null_mut(), class: std::ptr::null(),
            hkey: 0, hotkey: 0, icon: 0, process: 0 };
        unsafe { ShellExecuteExW(&mut i); }
    }
}
#[cfg(not(windows))]
mod win {
    use std::path::PathBuf;
    pub struct Guid;
    pub const BUREAUBLAD: Guid = Guid; pub const DOCUMENTEN: Guid = Guid; pub const DOWNLOADS: Guid = Guid;
    pub const AFBEELDINGEN: Guid = Guid; pub const MUZIEK: Guid = Guid; pub const VIDEOS: Guid = Guid; pub const PERSOONLIJK: Guid = Guid;
    pub fn map(_: &Guid) -> Option<PathBuf> { None }
    pub fn schijven() -> Vec<(char, u32, String)> { vec![] }
    pub const HKCR: isize = 0; pub const HKCU: isize = 0;
    pub fn reg_tekst(_: isize, _: &str, _: Option<&str>) -> Option<String> { None }
    pub fn reg(_: isize, _: &str, _: Option<&str>) -> Option<(u32, Vec<u8>)> { None }
    pub fn reg_lijst(_: isize, _: &str, _: &str) -> Vec<String> { vec![] }
    pub fn sleutel(_: isize, _: &str) -> bool { false }
    pub fn indirect(s: &str) -> String { s.to_string() }
    pub fn uitklappen(s: &str) -> String { s.to_string() }
    pub fn klembord_zet(_: &[PathBuf], _: bool) -> bool { false }
    pub fn klembord_lees() -> Option<(Vec<PathBuf>, bool)> { None }
    pub fn klembord_leeg() {}
    pub fn toets(_: i32) -> bool { false }
    pub fn eigenschappen(_: &std::path::Path) {}
}

fn exe_map() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default()
}
// eigen vaste plekken: portable, in <exe-map>\cache\plekken.txt (naam|pad per regel)
fn plekken_bestand() -> PathBuf { exe_map().join("cache").join("plekken.txt") }
fn lees_eigen() -> Vec<(String, PathBuf)> {
    std::fs::read_to_string(plekken_bestand()).unwrap_or_default().lines()
        .filter_map(|r| r.split_once('|').map(|(n, p)| (n.to_string(), PathBuf::from(p)))).collect()
}
fn bewaar_eigen(v: &[(String, PathBuf)]) {
    let _ = std::fs::create_dir_all(exe_map().join("cache"));
    let s: String = v.iter().map(|(n, p)| format!("{}|{}\n", n.replace('|', " "), p.display())).collect();
    let _ = std::fs::write(plekken_bestand(), s);
}
fn snelle_plekken() -> Vec<(String, PathBuf)> {
    let mut v = Vec::new();
    for (n, id) in [(t("Bureaublad", "Desktop"), &win::BUREAUBLAD), (t("Documenten", "Documents"), &win::DOCUMENTEN),
                    (t("Downloads", "Downloads"), &win::DOWNLOADS), (t("Afbeeldingen", "Pictures"), &win::AFBEELDINGEN),
                    (t("Muziek", "Music"), &win::MUZIEK), (t("Video's", "Videos"), &win::VIDEOS), (t("Mijn map", "My folder"), &win::PERSOONLIJK)] {
        if let Some(p) = win::map(id) { if p.exists() && !v.iter().any(|(_, q)| q == &p) { v.push((n.to_string(), p)); } }
    }
    if v.is_empty() { if let Ok(h) = std::env::var("USERPROFILE") { v.push((t("Mijn map", "My folder").into(), PathBuf::from(h))); } }
    v
}
fn schijf_plekken() -> Vec<(String, PathBuf)> {
    win::schijven().into_iter().map(|(l, soort, naam)| {
        let label = match soort {
            4 => format!("{} ({}:)", t("Netwerk", "Network"), l),
            5 => format!("{} ({}:)", t("Cd/dvd", "CD/DVD"), l),
            2 => format!("{} ({}:)", if naam.is_empty() { t("USB-stick", "USB drive").to_string() } else { naam }, l),
            _ => format!("{} ({}:)", if naam.is_empty() { t("Schijf", "Drive").to_string() } else { naam }, l),
        };
        (label, PathBuf::from(format!("{}:\\", l)))
    }).collect()
}

// ---------- bestanden ----------
#[derive(Clone)]
struct Item {
    pad: PathBuf,
    naam: String,
    map: bool,
    grootte: u64,
    datum: Option<SystemTime>,
}

fn verborgen(md: &std::fs::Metadata, naam: &str) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        let a = md.file_attributes();
        if a & 0x2 != 0 || a & 0x4 != 0 { return true; }
    }
    let _ = md;
    naam.starts_with('$') || naam.eq_ignore_ascii_case("desktop.ini") || naam.eq_ignore_ascii_case("thumbs.db")
}

fn lees_map(map: &Path) -> Result<Vec<Item>, String> {
    let lijst = std::fs::read_dir(map).map_err(|e| e.to_string())?;
    let mut v = Vec::new();
    for e in lijst.flatten() {
        let naam = e.file_name().to_string_lossy().to_string();
        let Ok(md) = e.metadata() else { continue };
        if verborgen(&md, &naam) { continue; }
        v.push(Item { pad: e.path(), naam, map: md.is_dir(), grootte: if md.is_dir() { 0 } else { md.len() }, datum: md.modified().ok() });
    }
    v.sort_by(|a, b| b.map.cmp(&a.map).then(a.naam.to_lowercase().cmp(&b.naam.to_lowercase())));
    Ok(v)
}

fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
const PLAATJES: &[&str] = &["png", "jpg", "jpeg", "gif", "bmp", "webp", "ico"];
const TEKSTEN: &[&str] = &["txt", "md", "py", "rs", "json", "bat", "cmd", "ps1", "log", "csv", "ini", "toml", "html", "htm", "css", "js", "ts", "xml", "yml", "yaml", "cfg", "spec", "rc", "nfo", "srt"];

// eigen getekende icoontjes (groot en duidelijk, geen kleine emoji)
fn soort(it: &Item) -> (egui::Color32, &'static str) {
    if it.map { return (egui::Color32::from_rgb(0xf2, 0xcc, 0x5a), ""); }
    let e = ext(&it.pad);
    if PLAATJES.contains(&e.as_str()) { (egui::Color32::from_rgb(0x4c, 0xaf, 0x6e), "IMG") }
    else if ["mp3", "wav", "ogg", "flac", "m4a"].contains(&e.as_str()) { (egui::Color32::from_rgb(0xd9, 0x5c, 0xa8), "MUZ") }
    else if ["mp4", "mkv", "avi", "mov", "webm"].contains(&e.as_str()) { (egui::Color32::from_rgb(0xe0, 0x6c, 0x3c), "VID") }
    else if ["exe", "bat", "cmd", "msi"].contains(&e.as_str()) { (egui::Color32::from_rgb(0x7f, 0x77, 0xdd), "EXE") }
    else if ["zip", "7z", "rar", "gz", "tar"].contains(&e.as_str()) { (egui::Color32::from_rgb(0xa0, 0x7a, 0x50), "ZIP") }
    else if e == "pdf" { (egui::Color32::from_rgb(0xc8, 0x3a, 0x3a), "PDF") }
    else if TEKSTEN.contains(&e.as_str()) { (egui::Color32::from_rgb(0x4a, 0x90, 0xd9), "TXT") }
    else { (egui::Color32::from_rgb(0x80, 0x7a, 0x95), "") }
}
fn teken_icoon(p: &egui::Painter, r: egui::Rect, it: &Item) {
    let (kleur, label) = soort(it);
    if it.map {
        let tab = egui::Rect::from_min_size(r.min + egui::vec2(1.0, 3.0), egui::vec2(r.width() * 0.45, 6.0));
        p.rect_filled(tab, 2.0, egui::Color32::from_rgb(0xd9, 0xb8, 0x4a));
        p.rect_filled(egui::Rect::from_min_max(r.min + egui::vec2(1.0, 7.0), r.max - egui::vec2(1.0, 2.0)), 3.0, kleur);
    } else {
        let pagina = egui::Rect::from_min_max(r.min + egui::vec2(4.0, 1.0), r.max - egui::vec2(4.0, 1.0));
        p.rect_filled(pagina, 3.0, kleur);
        if !label.is_empty() {
            p.text(pagina.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(9.5), egui::Color32::WHITE);
        }
    }
}

fn grootte(b: u64) -> String {
    let f = b as f64;
    if b < 1024 { format!("{} B", b) }
    else if f < 1024.0 * 1024.0 { format!("{:.0} KB", f / 1024.0) }
    else if f < 1024.0 * 1024.0 * 1024.0 { format!("{:.1} MB", f / 1048576.0) }
    else { format!("{:.2} GB", f / 1073741824.0) }
}

fn datum(d: Option<SystemTime>) -> String {
    d.map(|s| chrono::DateTime::<chrono::Local>::from(s).format("%d-%m-%Y %H:%M").to_string()).unwrap_or_default()
}

// openen met het standaardprogramma van Windows (werkmap = de schijf, zodat we nooit een map 'vasthouden')
fn open(p: &Path) {
    let root = p.ancestors().last().map(|r| r.to_path_buf()).unwrap_or_else(|| PathBuf::from("C:\\"));
    let mut c = std::process::Command::new("explorer");
    c.arg(p).current_dir(root);
    let _ = c.spawn();
}
fn wijs_aan(p: &Path) {
    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
}


// ---------- 1.1: rechtsklik "Nieuw", precies de lijst die Windows zelf ook laat zien ----------
#[derive(Clone)]
enum Hoe { Leeg, Sjabloon(PathBuf), Data(Vec<u8>), Opdracht(String) }
#[derive(Clone)]
struct NieuwSoort { naam: String, ext: String, hoe: Hoe }

fn sjabloon(f: &str) -> Option<PathBuf> {
    let p = PathBuf::from(f);
    if p.is_absolute() { return if p.is_file() { Some(p) } else { None }; }
    let mut plekken = vec![];
    if let Ok(r) = std::env::var("SystemRoot") { plekken.push(PathBuf::from(r).join("ShellNew")); }
    if let Ok(a) = std::env::var("APPDATA") { plekken.push(PathBuf::from(a).join("Microsoft\\Windows\\Templates")); }
    if let Ok(a) = std::env::var("ALLUSERSPROFILE") { plekken.push(PathBuf::from(a).join("Microsoft\\Windows\\Templates")); }
    plekken.into_iter().map(|m| m.join(f)).find(|q| q.is_file())
}
fn nieuw_soorten() -> Vec<NieuwSoort> {
    let mut lijst = win::reg_lijst(win::HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Discardable\\PostSetup\\ShellNew", "Classes");
    if lijst.is_empty() { lijst = [".lnk", ".txt", ".bmp", ".rtf", ".zip"].iter().map(|x| x.to_string()).collect(); }
    let mut v: Vec<NieuwSoort> = vec![];
    for e in lijst {
        if !e.starts_with('.') { continue; }
        let progid = win::reg_tekst(win::HKCR, &e, None).filter(|x| !x.is_empty());
        let mut sl = None;
        if let Some(pid) = &progid { let k = format!("{}\\{}\\ShellNew", e, pid); if win::sleutel(win::HKCR, &k) { sl = Some(k); } }
        if sl.is_none() { let k = format!("{}\\ShellNew", e); if win::sleutel(win::HKCR, &k) { sl = Some(k); } }
        let Some(k) = sl else { continue };
        let hoe = if e.eq_ignore_ascii_case(".lnk") { Hoe::Opdracht("rundll32.exe appwiz.cpl,NewLinkHere %1".into()) }
            else if let Some(c) = win::reg_tekst(win::HKCR, &k, Some("Command")) { Hoe::Opdracht(win::uitklappen(&c)) }
            else if let Some(f) = win::reg_tekst(win::HKCR, &k, Some("FileName")) { sjabloon(&win::uitklappen(&f)).map(Hoe::Sjabloon).unwrap_or(Hoe::Leeg) }
            else if let Some((typ, b)) = win::reg(win::HKCR, &k, Some("Data")) {
                if typ == 3 { Hoe::Data(b) } else {
                    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
                    Hoe::Data(String::from_utf16_lossy(&w).into_bytes())
                }
            }
            else if win::reg(win::HKCR, &k, Some("NullFile")).is_some() { Hoe::Leeg }
            else { continue };
        let mut naam = win::reg_tekst(win::HKCR, &k, Some("ItemName")).map(|x| win::indirect(&win::uitklappen(&x))).unwrap_or_default();
        if naam.is_empty() { if let Some(pid) = &progid {
            if let Some(f) = win::reg_tekst(win::HKCR, pid, Some("FriendlyTypeName")) { naam = win::indirect(&win::uitklappen(&f)); }
            if naam.is_empty() { naam = win::reg_tekst(win::HKCR, pid, None).map(|x| win::indirect(&win::uitklappen(&x))).unwrap_or_default(); }
        } }
        if naam.trim().is_empty() { naam = format!("{} {}", e.trim_start_matches('.').to_uppercase(), t("bestand", "file")); }
        if v.iter().any(|x| x.naam == naam) { continue; }
        v.push(NieuwSoort { naam, ext: e, hoe });
    }
    // vaste basis (nieuwe Kladblok/Paint zetten dit niet meer op de oude plek in het register)
    for (e, n_nl, n_en, altijd) in [(".txt", "Tekstdocument", "Text Document", true), (".bmp", "Bitmapafbeelding", "Bitmap image", false),
                                    (".py", "PY-bestand", "PY file", false), (".rtf", "RTF-document", "RTF document", false)] {
        if v.iter().any(|x| x.ext.eq_ignore_ascii_case(e)) { continue; }
        if !altijd && !win::sleutel(win::HKCR, e) { continue; }
        v.push(NieuwSoort { naam: t(n_nl, n_en).into(), ext: e.into(), hoe: Hoe::Leeg });
    }
    v.sort_by(|a, b| (a.ext != ".lnk").cmp(&(b.ext != ".lnk")).then(a.naam.to_lowercase().cmp(&b.naam.to_lowercase())));
    v
}
// maakt het nieuwe bestand; Some(pad) = daarna meteen de naam laten wijzigen (zoals Windows)
fn maak_nieuw(map: &Path, s: &NieuwSoort) -> Result<Option<PathBuf>, String> {
    // "Nieuw tekstdocument.txt" zoals Windows; namen met een hoofdletter in het midden (OpenDocument) blijven zoals ze zijn
    let soortnaam = if nl() && !s.naam.chars().skip(1).any(|c| c.is_uppercase()) {
        let mut c = s.naam.chars(); match c.next() { Some(f) => f.to_lowercase().collect::<String>() + c.as_str(), None => String::new() }
    } else { s.naam.clone() };
    let pad = vrije_naam(map, &format!("{} {}{}", t("Nieuw", "New"), soortnaam, s.ext));
    match &s.hoe {
        Hoe::Leeg => std::fs::write(&pad, b"").map_err(|e| e.to_string())?,
        Hoe::Sjabloon(b) => { std::fs::copy(b, &pad).map_err(|e| e.to_string())?; }
        Hoe::Data(d) => std::fs::write(&pad, d).map_err(|e| e.to_string())?,
        Hoe::Opdracht(c) => {
            // zoals Windows: eerst een leeg bestand, dan het programma (bv. de wizard voor een snelkoppeling) het laten afmaken
            std::fs::write(&pad, b"").map_err(|e| e.to_string())?;
            let c = c.replace("%1", &pad.display().to_string());
            let (prog, rest) = if let Some(r) = c.strip_prefix('"') {
                let e = r.find('"').unwrap_or(r.len());
                (r[..e].to_string(), r.get(e + 1..).unwrap_or("").trim().to_string())
            } else { match c.find(' ') { Some(i) => (c[..i].to_string(), c[i + 1..].trim().to_string()), None => (c.clone(), String::new()) } };
            #[cfg(windows)] { use std::os::windows::process::CommandExt; let _ = std::process::Command::new(prog).raw_arg(rest).current_dir(map).spawn(); }
            #[cfg(not(windows))] { let _ = (prog, rest); }
            return Ok(None);
        }
    }
    Ok(Some(pad))
}

// ---------- zoeken (zoals DraveSnelZoek) ----------
#[derive(Default)]
struct Zoektocht {
    gevonden: Mutex<Vec<Item>>,
    bekeken: AtomicUsize,
    klaar: AtomicBool,
    stop: AtomicBool,
    ms: std::sync::atomic::AtomicU64,
}
fn overslaan(n: &str) -> bool {
    matches!(n, "$recycle.bin" | "system volume information" | "windows" | "node_modules" | ".git" | "__pycache__" | "_internal" | "site-packages")
}
fn zoek(map: &Path, woorden: &[String], z: &Zoektocht) {
    let mut stapel = vec![map.to_path_buf()];
    while let Some(m) = stapel.pop() {
        if z.stop.load(Ordering::Relaxed) { return; }
        let Ok(lijst) = std::fs::read_dir(&m) else { continue };
        for e in lijst.flatten() {
            z.bekeken.fetch_add(1, Ordering::Relaxed);
            let echte = e.file_name().to_string_lossy().to_string();
            let naam = echte.to_lowercase();
            let Ok(soort) = e.file_type() else { continue };
            if woorden.iter().all(|w| naam.contains(w.as_str())) {
                let md = e.metadata().ok();
                let mut g = z.gevonden.lock().unwrap();
                if g.len() < MAX_ZOEK {
                    g.push(Item { pad: e.path(), naam: echte.clone(), map: soort.is_dir(),
                        grootte: md.as_ref().map(|m| if m.is_dir() { 0 } else { m.len() }).unwrap_or(0),
                        datum: md.and_then(|m| m.modified().ok()) });
                } else { z.stop.store(true, Ordering::Relaxed); }
            }
            if soort.is_dir() && !soort.is_symlink() && !overslaan(&naam) { stapel.push(e.path()); }
        }
    }
}

// ---------- voorbeeld ----------
enum Voorbeeld {
    Leeg,
    Laden(PathBuf),
    Plaatje(PathBuf, egui::TextureHandle, [usize; 2]),
    Tekst(PathBuf, String, bool),
    Info(PathBuf),
    Fout(PathBuf, String),
}
enum Geladen { Plaatje(egui::ColorImage, [usize; 2]), Tekst(String, bool), Fout(String) }

fn laad_voorbeeld(p: &Path) -> Geladen {
    let e = ext(p);
    if PLAATJES.contains(&e.as_str()) {
        match image::open(p) {
            Ok(i) => {
                let echt = [i.width() as usize, i.height() as usize];
                let i = if i.width() > 900 || i.height() > 900 { i.thumbnail(900, 900) } else { i };
                let r = i.to_rgba8();
                let (w, h) = r.dimensions();
                Geladen::Plaatje(egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], r.as_raw()), echt)
            }
            Err(err) => Geladen::Fout(err.to_string()),
        }
    } else {
        use std::io::Read;
        match std::fs::File::open(p) {
            Ok(f) => {
                let mut buf = Vec::new();
                let _ = f.take(MAX_TEKST as u64 + 1).read_to_end(&mut buf);
                let meer = buf.len() > MAX_TEKST;
                buf.truncate(MAX_TEKST);
                Geladen::Tekst(String::from_utf8_lossy(&buf).replace('\t', "    "), meer)
            }
            Err(err) => Geladen::Fout(err.to_string()),
        }
    }
}

// ---------- ordenen: verplaatsen, kopiëren, prullenbak ----------
#[derive(Clone, Copy, PartialEq)]
enum BijDubbel { Overslaan, BeideHouden, Vervangen }

#[derive(Default)]
struct Klus {
    gedaan: AtomicUsize,
    totaal: usize,
    klaar: AtomicBool,
    fouten: Mutex<Vec<String>>,
    overgeslagen: AtomicUsize,
}

fn naam_van(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() }

fn vrije_naam(map: &Path, naam: &str) -> PathBuf {
    let p = map.join(naam);
    if p.exists() { uniek(map, naam) } else { p }
}
fn uniek(map: &Path, naam: &str) -> PathBuf {
    let p = Path::new(naam);
    let stam = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| naam.to_string());
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for i in 2..10000 {
        let kandidaat = map.join(format!("{} ({}){}", stam, i, ext));
        if !kandidaat.exists() { return kandidaat; }
    }
    map.join(naam)
}

fn kopieer_alles(van: &Path, naar: &Path) -> std::io::Result<()> {
    if van.is_dir() {
        std::fs::create_dir_all(naar)?;
        for e in std::fs::read_dir(van)? {
            let e = e?;
            kopieer_alles(&e.path(), &naar.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(van, naar).map(|_| ())
    }
}

fn doe_klus(paden: Vec<PathBuf>, doel: PathBuf, kopie: bool, bij: BijDubbel, k: Arc<Klus>) {
    for van in paden {
        let naam = naam_van(&van);
        let mut naar = doel.join(&naam);
        let fout = |s: String| k.fouten.lock().unwrap().push(format!("{}: {}", naam, s));
        if doel.starts_with(&van) {
            fout(t("een map kan niet in zichzelf", "a folder cannot go inside itself").into());
        } else if !kopie && van.parent() == Some(doel.as_path()) {
            k.overgeslagen.fetch_add(1, Ordering::Relaxed); // staat er al
        } else {
            let mut ga = true;
            if naar.exists() {
                if kopie && van.parent() == Some(doel.as_path()) {
                    naar = uniek(&doel, &naam); // kopie in dezelfde map: "naam (2)"
                } else {
                    match bij {
                        BijDubbel::Overslaan => { ga = false; k.overgeslagen.fetch_add(1, Ordering::Relaxed); }
                        BijDubbel::BeideHouden => naar = uniek(&doel, &naam),
                        BijDubbel::Vervangen => {
                            if let Err(e) = trash::delete(&naar) { fout(e.to_string()); ga = false; }
                        }
                    }
                }
            }
            if ga {
                let r = if kopie { kopieer_alles(&van, &naar) } else {
                    std::fs::rename(&van, &naar).or_else(|_| {
                        // andere schijf: eerst kopiëren, dan pas het origineel weghalen
                        kopieer_alles(&van, &naar)?;
                        if van.is_dir() { std::fs::remove_dir_all(&van) } else { std::fs::remove_file(&van) }
                    })
                };
                if let Err(e) = r { fout(e.to_string()); }
            }
        }
        k.gedaan.fetch_add(1, Ordering::Relaxed);
    }
    k.klaar.store(true, Ordering::Relaxed);
}

fn submappen(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p).map(|l| l.flatten()
        .filter(|e| e.metadata().map(|m| m.is_dir() && !verborgen(&m, &e.file_name().to_string_lossy())).unwrap_or(false))
        .map(|e| e.path()).collect()).unwrap_or_default();
    v.sort_by_key(|p| naam_van(p).to_lowercase());
    v
}

enum Dialoog {
    Hernoem { pad: PathBuf, naam: String, fout: Option<String>, eerste: bool },
    NieuweMap { naam: String, fout: Option<String>, eerste: bool },
    Verwijder { paden: Vec<PathBuf> },
    Kies { paden: Vec<PathBuf>, kopie: bool, doel: PathBuf, mappen: Vec<PathBuf> },
    Dubbel { paden: Vec<PathBuf>, kopie: bool, doel: PathBuf, aantal: usize },
    Over,
    PlekNaam { pad: PathBuf, naam: String, eerste: bool },
}

enum Doe { Hernoem, NieuweMap, Verwijder, Verplaats, Kopieer, Alles, Open, Knip, Kopie, Plak(Option<PathBuf>), Eigenschap(Option<PathBuf>), Nieuw(usize), Ververs }

// ---------- de app ----------
struct App {
    map: PathBuf,
    adres: String,
    items: Vec<Item>,
    fout: Option<String>,
    laden: Option<Arc<Mutex<Option<Result<Vec<Item>, String>>>>>,
    terug: Vec<PathBuf>,
    gekozen: Option<PathBuf>,
    selectie: std::collections::HashSet<PathBuf>,
    anker: Option<usize>,
    voorbeeld: Voorbeeld,
    vb_kanaal: Option<Arc<Mutex<Option<(PathBuf, Geladen)>>>>,
    woord: String,
    tocht: Option<Arc<Zoektocht>>,
    start: Instant,
    duur: f32,
    plekken: Vec<(String, PathBuf)>,
    eigen: Vec<(String, PathBuf)>,
    schijven: Vec<(String, PathBuf)>,
    schijf_tijd: Instant,
    dialoog: Option<Dialoog>,
    klus: Option<(Arc<Klus>, bool)>,
    melding: Option<(String, Instant)>,
    sleep: Option<(egui::Pos2, std::collections::HashSet<PathBuf>)>,
    wacht_kies: Option<PathBuf>,
    demo_verplaats: bool,
    demo_zoek: Option<String>,
    // 1.1
    soorten: Vec<NieuwSoort>,
    slepen: Option<Vec<PathBuf>>,
    plek_vakken: Vec<(egui::Rect, PathBuf)>,
    v_was: bool,
    tabs: Vec<(PathBuf, Vec<PathBuf>)>,
    actief: usize,
}

impl App {
    fn new() -> Self {
        let plekken = snelle_plekken();
        let mut start = plekken.first().map(|(_, p)| p.clone()).unwrap_or_else(|| PathBuf::from("C:\\"));
        // gestart met een map of bestand (bv. "Openen met")? Dan daar beginnen; een bestand wordt meteen gekozen.
        let mut wacht_kies = None;
        let args: Vec<String> = std::env::args().collect();
        if let Some(a) = std::env::args().skip(1).find(|a| !a.starts_with("--")) {
            let p = PathBuf::from(a.trim_matches('"'));
            if p.is_dir() { start = p; }
            else if p.is_file() { if let Some(m) = p.parent() { start = m.to_path_buf(); wacht_kies = Some(p); } }
        }
        let mut a = App { map: start.clone(), adres: String::new(), items: vec![], fout: None, laden: None, terug: vec![],
            gekozen: None, selectie: Default::default(), anker: None, voorbeeld: Voorbeeld::Leeg, vb_kanaal: None,
            woord: String::new(), tocht: None, start: Instant::now(), duur: 0.0, plekken, eigen: lees_eigen(), schijven: schijf_plekken(), schijf_tijd: Instant::now(), dialoog: None, klus: None, melding: None, sleep: None, wacht_kies, demo_verplaats: args.iter().any(|a| a == "--verplaats"),
            demo_zoek: args.iter().find_map(|a| a.strip_prefix("--zoek=").map(String::from)),
            soorten: nieuw_soorten(), slepen: None, plek_vakken: vec![], v_was: false,
            tabs: vec![(start.clone(), vec![])], actief: 0 };
        if args.iter().any(|a| a == "--over") { a.dialoog = Some(Dialoog::Over); }
        a.ga_naar(start, false);
        a
    }

    // tabbladen: elk tabblad onthoudt zijn eigen map en zijn eigen Terug-lijst
    fn naar_tab(&mut self, i: usize) {
        if i >= self.tabs.len() || i == self.actief { return; }
        self.tabs[self.actief] = (self.map.clone(), std::mem::take(&mut self.terug));
        self.actief = i;
        let (m, terug) = self.tabs[i].clone();
        if let Some(z) = &self.tocht { z.stop.store(true, Ordering::Relaxed); }
        self.tocht = None; self.woord.clear();
        self.ga_naar(m, false);
        self.terug = terug;
    }
    fn nieuwe_tab(&mut self) {
        self.tabs[self.actief] = (self.map.clone(), self.terug.clone());
        let start = self.plekken.first().map(|(_, p)| p.clone()).unwrap_or_else(|| self.map.clone());
        self.tabs.push((start.clone(), vec![]));
        let n = self.tabs.len() - 1;
        self.actief = n;
        self.ga_naar(start, false); self.terug.clear();
    }
    fn sluit_tab(&mut self, i: usize) {
        if self.tabs.len() <= 1 || i >= self.tabs.len() { return; }
        if i == self.actief {
            self.tabs.remove(i);
            self.actief = i.min(self.tabs.len() - 1);
            let (m, terug) = self.tabs[self.actief].clone();
            self.ga_naar(m, false); self.terug = terug;
        } else {
            self.tabs.remove(i);
            if i < self.actief { self.actief -= 1; }
        }
    }

    fn ga_naar(&mut self, p: PathBuf, onthoud: bool) {
        if onthoud && p != self.map { self.terug.push(self.map.clone()); }
        if let Some(z) = &self.tocht { z.stop.store(true, Ordering::Relaxed); }
        self.tocht = None;
        self.map = p.clone();
        self.adres = p.display().to_string();
        self.gekozen = None;
        self.selectie.clear();
        self.anker = None;
        self.voorbeeld = Voorbeeld::Leeg;
        self.ververs();
    }

    // de lijst opnieuw lezen (na naam wijzigen, verwijderen enz.), keuze blijft staan als het bestand er nog is
    fn ververs(&mut self) {
        let p = self.map.clone();
        let kanaal = Arc::new(Mutex::new(None));
        let k2 = kanaal.clone();
        std::thread::spawn(move || { let r = lees_map(&p); *k2.lock().unwrap() = Some(r); });
        self.laden = Some(kanaal);
        if self.tocht.is_some() { self.zoeken(); }
        self.selectie.retain(|p| p.exists());
        if self.gekozen.as_ref().map(|g| !g.exists()).unwrap_or(false) { self.gekozen = None; self.voorbeeld = Voorbeeld::Leeg; }
    }

    fn alle_plekken(&self) -> Vec<(String, PathBuf)> {
        self.plekken.iter().chain(self.eigen.iter()).chain(self.schijven.iter()).cloned().collect()
    }
    fn meld(&mut self, s: String) { self.melding = Some((s, Instant::now())); }

    fn kies(&mut self, it: &Item, ctx: &egui::Context) {
        self.gekozen = Some(it.pad.clone());
        let e = ext(&it.pad);
        if it.map || !(PLAATJES.contains(&e.as_str()) || TEKSTEN.contains(&e.as_str())) {
            self.voorbeeld = Voorbeeld::Info(it.pad.clone());
            return;
        }
        self.voorbeeld = Voorbeeld::Laden(it.pad.clone());
        let kanaal = Arc::new(Mutex::new(None));
        let (k2, p, c) = (kanaal.clone(), it.pad.clone(), ctx.clone());
        std::thread::spawn(move || { let g = laad_voorbeeld(&p); *k2.lock().unwrap() = Some((p, g)); c.request_repaint(); });
        self.vb_kanaal = Some(kanaal);
    }

    fn zoeken(&mut self) {
        if let Some(z) = &self.tocht { z.stop.store(true, Ordering::Relaxed); }
        let woorden: Vec<String> = self.woord.to_lowercase().split_whitespace().map(String::from).collect();
        if woorden.is_empty() { self.tocht = None; return; }
        let z = Arc::new(Zoektocht::default());
        let (z2, map) = (z.clone(), self.map.clone());
        let t0 = Instant::now();
        std::thread::spawn(move || { zoek(&map, &woorden, &z2); z2.ms.store(t0.elapsed().as_millis() as u64, Ordering::Relaxed); z2.klaar.store(true, Ordering::Relaxed); });
        self.tocht = Some(z);
        self.start = Instant::now();
    }

    fn gekozen_lijst(&self, lijst: &[Item]) -> Vec<PathBuf> {
        lijst.iter().filter(|i| self.selectie.contains(&i.pad)).map(|i| i.pad.clone()).collect()
    }

    fn doe(&mut self, d: Doe, lijst: &[Item]) {
        let paden = self.gekozen_lijst(lijst);
        match d {
            Doe::Alles => { self.selectie = lijst.iter().map(|i| i.pad.clone()).collect(); }
            Doe::NieuweMap => { if self.tocht.is_none() { self.dialoog = Some(Dialoog::NieuweMap { naam: t("Nieuwe map", "New folder").into(), fout: None, eerste: true }); } }
            Doe::Open => { if let Some(p) = paden.first() { if p.is_dir() { self.ga_naar(p.clone(), true); } else { open(p); } } }
            Doe::Ververs => self.ververs(),
            Doe::Plak(doel) => {
                if self.tocht.is_some() && doel.is_none() { return; }
                let doel = doel.unwrap_or_else(|| self.map.clone());
                match win::klembord_lees() {
                    Some((p, knip)) => { if knip { win::klembord_leeg(); } self.naar_map(p, doel, !knip); }
                    None => self.meld(t("Er staat niets om te plakken op het klembord.", "There is nothing to paste on the clipboard.").into()),
                }
            }
            Doe::Eigenschap(Some(p)) => win::eigenschappen(&p),
            Doe::Nieuw(i) => {
                if self.tocht.is_some() { return; }
                if let Some(s) = self.soorten.get(i).cloned() {
                    match maak_nieuw(&self.map, &s) {
                        Ok(Some(pad)) => { self.selectie.clear(); self.selectie.insert(pad.clone()); self.gekozen = Some(pad.clone());
                                           self.dialoog = Some(Dialoog::Hernoem { naam: naam_van(&pad), pad, fout: None, eerste: true }); self.ververs(); }
                        Ok(None) => { self.ververs(); }
                        Err(e) => self.meld(format!("{} {}", t("Maken niet gelukt:", "Could not create:"), e)),
                    }
                }
            }
            _ if paden.is_empty() => {}
            Doe::Eigenschap(None) => win::eigenschappen(&paden[0]),
            Doe::Knip | Doe::Kopie => {
                let knip = matches!(d, Doe::Knip);
                if win::klembord_zet(&paden, knip) {
                    self.meld(format!("{} {}", paden.len(), if knip { t("geknipt. Ga naar een map en kies Plakken (Ctrl + V).", "cut. Go to a folder and choose Paste (Ctrl + V).") }
                                                            else { t("gekopieerd. Ga naar een map en kies Plakken (Ctrl + V).", "copied. Go to a folder and choose Paste (Ctrl + V).") }));
                }
            }
            Doe::Hernoem => { if paden.len() == 1 { self.dialoog = Some(Dialoog::Hernoem { naam: naam_van(&paden[0]), pad: paden[0].clone(), fout: None, eerste: true }); } }
            Doe::Verwijder => self.dialoog = Some(Dialoog::Verwijder { paden }),
            Doe::Verplaats | Doe::Kopieer => {
                let doel = self.map.clone();
                self.dialoog = Some(Dialoog::Kies { paden, kopie: matches!(d, Doe::Kopieer), mappen: submappen(&doel), doel });
            }
        }
    }

    // verplaatsen of kopiëren naar een map (slepen en plakken); vraagt eerst bij dubbele namen
    fn naar_map(&mut self, paden: Vec<PathBuf>, doel: PathBuf, kopie: bool) {
        let paden: Vec<PathBuf> = paden.into_iter().filter(|p| !doel.starts_with(p)).collect();
        if paden.is_empty() { self.meld(t("Een map kan niet in zichzelf.", "A folder cannot go into itself.").into()); return; }
        if !kopie && paden.iter().all(|p| p.parent() == Some(doel.as_path())) { return; }
        let dubbel = paden.iter().filter(|p| doel.join(naam_van(p)).exists() && p.parent() != Some(doel.as_path())).count();
        if dubbel > 0 { self.dialoog = Some(Dialoog::Dubbel { paden, kopie, doel, aantal: dubbel }); }
        else { self.start_klus(paden, doel, kopie, BijDubbel::BeideHouden); }
    }

    fn start_klus(&mut self, paden: Vec<PathBuf>, doel: PathBuf, kopie: bool, bij: BijDubbel) {
        let k = Arc::new(Klus { totaal: paden.len(), ..Default::default() });
        let k2 = k.clone();
        std::thread::spawn(move || doe_klus(paden, doel, kopie, bij, k2));
        self.klus = Some((k, kopie));
    }

    fn knop(ui: &mut egui::Ui, tekst: &str, aan: bool, breed: f32) -> egui::Response {
        ui.add(egui::Button::new(egui::RichText::new(tekst).size(18.0).color(if aan { ACHTER } else { TEKST }))
            .fill(if aan { ACCENT } else { VAK2 }).corner_radius(10.0).min_size(egui::vec2(breed, 40.0)))
    }
    fn knop_aan(ui: &mut egui::Ui, tekst: &str, mag: bool) -> bool {
        ui.add_enabled(mag, egui::Button::new(egui::RichText::new(tekst).size(17.0).color(TEKST))
            .fill(VAK2).corner_radius(9.0).min_size(egui::vec2(0.0, 36.0))).clicked()
    }

    // ---- de vensters met een vraag ----
    fn toon_dialoog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dialoog.take() else { return };
        let mut sluit = false;
        let mut klus: Option<(Vec<PathBuf>, PathBuf, bool, BijDubbel)> = None;
        let mut volgende: Option<Dialoog> = None;
        let titel = match &d {
            Dialoog::Hernoem { .. } => t("Naam wijzigen", "Rename"),
            Dialoog::NieuweMap { .. } => t("Nieuwe map", "New folder"),
            Dialoog::Verwijder { .. } => t("Verwijderen", "Delete"),
            Dialoog::Kies { kopie: true, .. } => t("Kopiëren naar...", "Copy to..."),
            Dialoog::Kies { .. } => t("Verplaatsen naar...", "Move to..."),
            Dialoog::Dubbel { .. } => t("Bestaat al", "Already exists"),
            Dialoog::Over => t("Over DraveVerkenner", "About DraveVerkenner"),
            Dialoog::PlekNaam { .. } => t("Vastzetten als plek", "Pin as place"),
        };
        egui::Window::new(egui::RichText::new(titel).size(22.0).strong().color(ACCENT))
            .collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::window(&ctx.style()).fill(VAK).inner_margin(18.0).stroke(egui::Stroke::new(2.0, ACCENT)))
            .show(ctx, |ui| {
            ui.set_min_width(520.0);
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
            match &mut d {
                Dialoog::Hernoem { pad, naam, fout, eerste } => {
                    ui.label(egui::RichText::new(t("Nieuwe naam:", "New name:")).size(18.0).color(TEKST));
                    let uit = egui::TextEdit::singleline(naam).font(egui::FontId::proportional(22.0)).desired_width(f32::INFINITY).show(ui);
                    let veld = uit.response.clone();
                    if *eerste {
                        // alleen het naamdeel kiezen; de extensie (.txt, .png ...) blijft staan, zoals in Windows
                        veld.request_focus();
                        let tot = if pad.is_dir() { naam.chars().count() } else {
                            match naam.rfind('.') { Some(i) if i > 0 => naam[..i].chars().count(), _ => naam.chars().count() } };
                        let mut st = uit.state;
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(tot))));
                        st.store(ui.ctx(), veld.id);
                        *eerste = false;
                    }
                    if let Some(f) = fout { ui.label(egui::RichText::new(f.as_str()).size(16.0).color(egui::Color32::from_rgb(0xff, 0x8a, 0x8a))); }
                    ui.label(egui::RichText::new(t("De extensie (bijv. .txt) blijft gewoon staan.", "The extension (e.g. .txt) stays as it is.")).size(14.0).color(ZACHT));
                    ui.add_space(8.0);
                    let enter = veld.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if Self::knop(ui, t("Wijzigen", "Rename"), true, 140.0).clicked() || enter {
                            let n = naam.trim().to_string();
                            let nieuw = pad.parent().map(|m| m.join(&n)).unwrap_or_default();
                            if n.is_empty() || n.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
                                *fout = Some(t("Deze naam mag niet (geen \\ / : * ? \" < > |).", "This name is not allowed.").into());
                            } else if nieuw == *pad { sluit = true; }
                            else if nieuw.exists() && !n.eq_ignore_ascii_case(&naam_van(pad)) {
                                *fout = Some(t("Er is al iets met deze naam.", "Something with this name already exists.").into());
                            } else {
                                match std::fs::rename(&*pad, &nieuw) {
                                    Ok(_) => { self.selectie.clear(); self.selectie.insert(nieuw.clone()); self.gekozen = Some(nieuw); sluit = true;
                                               self.meld(format!("{} {}", t("Naam gewijzigd in", "Renamed to"), n)); }
                                    Err(e) => *fout = Some(e.to_string()),
                                }
                            }
                        }
                        if Self::knop(ui, t("Annuleren", "Cancel"), false, 140.0).clicked() || esc { sluit = true; }
                    });
                }
                Dialoog::NieuweMap { naam, fout, eerste } => {
                    ui.label(egui::RichText::new(format!("{} {}", t("Maak een nieuwe map in", "Make a new folder in"), self.map.display())).size(16.0).color(ZACHT));
                    let uit = egui::TextEdit::singleline(naam).font(egui::FontId::proportional(22.0)).desired_width(f32::INFINITY).show(ui);
                    let veld = uit.response.clone();
                    if *eerste {
                        veld.request_focus();
                        let mut st = uit.state;
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(naam.chars().count()))));
                        st.store(ui.ctx(), veld.id);
                        *eerste = false;
                    }
                    if let Some(f) = fout { ui.label(egui::RichText::new(f.as_str()).size(16.0).color(egui::Color32::from_rgb(0xff, 0x8a, 0x8a))); }
                    ui.add_space(8.0);
                    let enter = veld.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        if Self::knop(ui, t("Maken", "Create"), true, 140.0).clicked() || enter {
                            let n = naam.trim().to_string();
                            let nieuw = self.map.join(&n);
                            if n.is_empty() || n.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
                                *fout = Some(t("Deze naam mag niet.", "This name is not allowed.").into());
                            } else if nieuw.exists() { *fout = Some(t("Er is al iets met deze naam.", "Something with this name already exists.").into()); }
                            else {
                                match std::fs::create_dir(&nieuw) {
                                    Ok(_) => { self.selectie.clear(); self.selectie.insert(nieuw); sluit = true; self.meld(format!("{} {}", t("Map gemaakt:", "Folder created:"), n)); }
                                    Err(e) => *fout = Some(e.to_string()),
                                }
                            }
                        }
                        if Self::knop(ui, t("Annuleren", "Cancel"), false, 140.0).clicked() || esc { sluit = true; }
                    });
                }
                Dialoog::Verwijder { paden } => {
                    let wat = if paden.len() == 1 { format!("\"{}\"", naam_van(&paden[0])) } else { format!("{} {}", paden.len(), t("dingen", "items")) };
                    ui.label(egui::RichText::new(format!("{} {} {}", t("Weet je het zeker?", "Are you sure?"), wat, t("gaat naar de Prullenbak.", "goes to the Recycle Bin."))).size(19.0).color(TEKST));
                    ui.label(egui::RichText::new(t("Je kunt het daar altijd terughalen.", "You can always get it back from there.")).size(16.0).color(ZACHT));
                    for p in paden.iter().take(6) { ui.label(egui::RichText::new(format!("•  {}", naam_van(p))).size(16.0).color(ZACHT)); }
                    if paden.len() > 6 { ui.label(egui::RichText::new(format!("   ... {} {}", paden.len() - 6, t("meer", "more"))).size(16.0).color(ZACHT)); }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if Self::knop(ui, t("Ja, naar de Prullenbak", "Yes, to the Recycle Bin"), true, 240.0).clicked() {
                            let mut goed = 0; let mut fouten = vec![];
                            for p in paden.iter() { match trash::delete(p) { Ok(_) => goed += 1, Err(e) => fouten.push(format!("{}: {}", naam_van(p), e)) } }
                            self.selectie.clear();
                            let mut m = format!("{} {}", goed, t("naar de Prullenbak verplaatst.", "moved to the Recycle Bin."));
                            if !fouten.is_empty() { m += &format!("  {} {}", t("Niet gelukt:", "Failed:"), fouten.join("; ")); }
                            self.meld(m); sluit = true;
                        }
                        if Self::knop(ui, t("Nee", "No"), false, 120.0).clicked() || esc { sluit = true; }
                    });
                }
                Dialoog::Kies { paden, kopie, doel, mappen } => {
                    let wat = if paden.len() == 1 { format!("\"{}\"", naam_van(&paden[0])) } else { format!("{} {}", paden.len(), t("dingen", "items")) };
                    ui.label(egui::RichText::new(format!("{} {}", wat, if *kopie { t("kopiëren naar:", "copy to:") } else { t("verplaatsen naar:", "move to:") })).size(18.0).color(TEKST));
                    ui.label(egui::RichText::new(doel.display().to_string()).size(18.0).strong().color(ACCENT));
                    ui.add_space(6.0);
                    let mut nieuw_doel: Option<PathBuf> = None;
                    ui.horizontal_wrapped(|ui| {
                        if let Some(o) = doel.parent() { if Self::knop_aan(ui, t("⬆ Omhoog", "⬆ Up"), true) { nieuw_doel = Some(o.to_path_buf()); } }
                        for (n, p) in self.alle_plekken() { if Self::knop_aan(ui, &n, true) { nieuw_doel = Some(p); } }
                    });
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(t("Klik op een map om erin te gaan:", "Click a folder to go into it:")).size(15.0).color(ZACHT));
                    egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                        if mappen.is_empty() { ui.label(egui::RichText::new(t("(geen mappen hierin)", "(no folders here)")).size(16.0).color(ZACHT)); }
                        for m in mappen.iter() {
                            let r = ui.add(egui::Button::new(egui::RichText::new(naam_van(m)).size(17.0).color(TEKST)).fill(ACHTER)
                                .min_size(egui::vec2(ui.available_width(), 30.0)));
                            if r.clicked() { nieuw_doel = Some(m.clone()); }
                        }
                    });
                    if let Some(n) = nieuw_doel { *mappen = submappen(&n); *doel = n; }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if Self::knop(ui, t("Hierheen", "Here"), true, 160.0).clicked() {
                            let dubbel = paden.iter().filter(|p| doel.join(naam_van(p)).exists() && p.parent() != Some(doel.as_path())).count();
                            if dubbel > 0 { volgende = Some(Dialoog::Dubbel { paden: paden.clone(), kopie: *kopie, doel: doel.clone(), aantal: dubbel }); }
                            else { klus = Some((paden.clone(), doel.clone(), *kopie, BijDubbel::BeideHouden)); }
                            sluit = true;
                        }
                        if Self::knop(ui, t("Annuleren", "Cancel"), false, 140.0).clicked() || esc { sluit = true; }
                    });
                }
                Dialoog::Dubbel { paden, kopie, doel, aantal } => {
                    ui.label(egui::RichText::new(format!("{} {} {}", aantal, t("ding(en) met dezelfde naam staan er al.", "item(s) with the same name are already there."), t("Wat wil je doen?", "What do you want to do?"))).size(18.0).color(TEKST));
                    ui.add_space(10.0);
                    for (bij, tekst, uitleg) in [
                        (BijDubbel::BeideHouden, t("Beide houden", "Keep both"), t("het nieuwe krijgt (2) achter de naam", "the new one gets (2) after its name")),
                        (BijDubbel::Overslaan, t("Overslaan", "Skip"), t("die laat ik met rust", "leave those alone")),
                        (BijDubbel::Vervangen, t("Vervangen", "Replace"), t("het oude gaat naar de Prullenbak", "the old one goes to the Recycle Bin"))] {
                        ui.horizontal(|ui| {
                            if Self::knop(ui, tekst, bij == BijDubbel::BeideHouden, 180.0).clicked() { klus = Some((paden.clone(), doel.clone(), *kopie, bij)); sluit = true; }
                            ui.label(egui::RichText::new(uitleg).size(16.0).color(ZACHT));
                        });
                        ui.add_space(4.0);
                    }
                    if Self::knop(ui, t("Annuleren", "Cancel"), false, 180.0).clicked() || esc { sluit = true; }
                }
                Dialoog::Over => {
                    ui.label(egui::RichText::new(format!("DraveVerkenner {}", VERSIE)).size(26.0).strong().color(TEKST));
                    ui.label(egui::RichText::new(t("Snel kijken, zoeken, openen en ordenen. Met een voorbeeldscherm.",
                        "Look, search, open and organise, fast. With a preview screen.")).size(17.0).color(ZACHT));
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(t("Veilig: verwijderen gaat altijd naar de Prullenbak, en overschrijven gebeurt nooit zonder te vragen.",
                        "Safe: deleting always goes to the Recycle Bin, and nothing is overwritten without asking.")).size(16.0).color(TEKST));
                    ui.label(egui::RichText::new(t("Portable: je eigen plekken staan in de map cache naast het programma.",
                        "Portable: your own places are stored in the cache folder next to the program.")).size(16.0).color(TEKST));
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new(t("Gemaakt door Roger & Claudio - Dravenlock", "Made by Roger & Claudio - Dravenlock")).size(18.0).strong().color(ACCENT));
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(t("Dit programma is gratis. Vind je het fijn? Een kleine gift helpt ons verder te maken.",
                        "This program is free. Do you like it? A small donation helps us make more.")).size(16.0).color(TEKST));
                    ui.add_space(6.0);
                    if Self::knop(ui, t("Doneren via PayPal", "Donate via PayPal"), true, 300.0).clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(DONEER)); }
                    ui.add_space(4.0);
                    ui.hyperlink_to(egui::RichText::new(DONEER).size(16.0).color(ACCENT), DONEER);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(t("Vragen of ideeën:", "Questions or ideas:")).size(16.0).color(ZACHT));
                        ui.hyperlink_to(egui::RichText::new(MAIL).size(16.0).color(ACCENT), format!("mailto:{}", MAIL));
                    });
                    ui.add_space(12.0);
                    if Self::knop(ui, t("Sluiten", "Close"), false, 160.0).clicked() || esc { sluit = true; }
                }
                Dialoog::PlekNaam { pad, naam, eerste } => {
                    ui.label(egui::RichText::new(pad.display().to_string()).size(16.0).color(ZACHT));
                    ui.label(egui::RichText::new(t("Welke naam wil je zien in het lijstje?", "Which name do you want to see in the list?")).size(17.0).color(TEKST));
                    let veld = ui.add(egui::TextEdit::singleline(naam).font(egui::FontId::proportional(22.0)).desired_width(f32::INFINITY));
                    if *eerste { veld.request_focus(); *eerste = false; }
                    let enter = veld.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if Self::knop(ui, t("Vastzetten", "Pin"), true, 140.0).clicked() || enter {
                            let n = if !naam.trim().is_empty() { naam.trim().to_string() } else if !naam_van(pad).is_empty() { naam_van(pad) } else { pad.display().to_string() };
                            self.eigen.retain(|(_, q)| q != pad);
                            self.eigen.push((n.clone(), pad.clone()));
                            bewaar_eigen(&self.eigen);
                            self.meld(format!("{} {}", t("Vastgezet:", "Pinned:"), n));
                            sluit = true;
                        }
                        if Self::knop(ui, t("Annuleren", "Cancel"), false, 140.0).clicked() || esc { sluit = true; }
                    });
                }
            }
        });
        if let Some((p, doel, kopie, bij)) = klus { self.start_klus(p, doel, kopie, bij); }
        if let Some(v) = volgende { self.dialoog = Some(v); }
        else if !sluit { self.dialoog = Some(d); }
        else { self.ververs(); }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        // klaar met lezen?
        if let Some(k) = self.laden.clone() {
            if let Some(r) = k.lock().unwrap().take() {
                match r { Ok(v) => { self.items = v; self.fout = None; } Err(e) => { self.items.clear(); self.fout = Some(e); } }
                if let Some(w) = self.wacht_kies.take() {
                    if let Some(it) = self.items.iter().find(|i| i.pad == w).cloned() { self.selectie.insert(it.pad.clone()); self.kies(&it, ctx); }
                    if self.demo_verplaats { self.demo_verplaats = false; let l = self.items.clone(); self.doe(Doe::Verplaats, &l); }
                }
                if let Some(w) = self.demo_zoek.take() { self.woord = w; self.zoeken(); }
                self.laden = None;
            } else { ctx.request_repaint(); }
        }
        if let Some(k) = self.vb_kanaal.clone() {
            if let Some((p, g)) = k.lock().unwrap().take() {
                if self.gekozen.as_ref() == Some(&p) {
                    self.voorbeeld = match g {
                        Geladen::Plaatje(img, echt) => Voorbeeld::Plaatje(p, ctx.load_texture("voorbeeld", img, egui::TextureOptions::LINEAR), echt),
                        Geladen::Tekst(s, meer) => Voorbeeld::Tekst(p, s, meer),
                        Geladen::Fout(e) => Voorbeeld::Fout(p, e),
                    };
                }
                self.vb_kanaal = None;
            }
        }
        // klus (verplaatsen/kopiëren) klaar?
        if let Some((k, kopie)) = self.klus.clone() {
            if k.klaar.load(Ordering::Relaxed) {
                let f = k.fouten.lock().unwrap().clone();
                let over = k.overgeslagen.load(Ordering::Relaxed);
                let goed = k.totaal - f.len() - over;
                let mut m = format!("{} {}", goed, if kopie { t("gekopieerd.", "copied.") } else { t("verplaatst.", "moved.") });
                if over > 0 { m += &format!(" {} {}", over, t("overgeslagen.", "skipped.")); }
                if !f.is_empty() { m += &format!("  {} {}", t("Niet gelukt:", "Failed:"), f.join("; ")); }
                self.klus = None; self.selectie.clear(); self.meld(m); self.ververs();
            } else { ctx.request_repaint(); }
        }
        let zoek_bezig = self.tocht.as_ref().map(|z| !z.klaar.load(Ordering::Relaxed)).unwrap_or(false);
        if zoek_bezig { ctx.request_repaint(); self.duur = self.start.elapsed().as_secs_f32(); }

        // de lijst die nu te zien is (map of zoekresultaten)
        let (lijst, kop): (Vec<Item>, String) = if let Some(z) = &self.tocht {
            let g = z.gevonden.lock().unwrap().clone();
            let b = z.bekeken.load(Ordering::Relaxed);
            let kop = if zoek_bezig { format!("{} {} {} ({:.1} s)", t("Bezig met zoeken...", "Searching..."), b, t("bekeken", "checked"), self.duur) }
                      else { format!("{} {} ({} {}, {:.2} s){}", g.len(), t("gevonden", "found"), b, t("bekeken", "checked"), self.duur,
                             if g.len() >= MAX_ZOEK { t(" - eerste 500", " - first 500") } else { "" }) };
            let kop = if zoek_bezig { kop } else { kop.replace(&format!("{:.2} s", self.duur), &format!("{:.2} s", z.ms.load(Ordering::Relaxed) as f32 / 1000.0)) };
            (g, kop)
        } else if self.laden.is_some() && self.items.is_empty() {
            (vec![], t("Even laden...", "Loading...").to_string())
        } else if let Some(f) = &self.fout {
            (vec![], format!("{} {}", t("Kan deze map niet openen:", "Cannot open this folder:"), f))
        } else {
            let mappen = self.items.iter().filter(|i| i.map).count();
            (self.items.clone(), format!("{} {}, {} {}", mappen, t("mappen", "folders"), self.items.len() - mappen, t("bestanden", "files")))
        };
        let aantal = self.gekozen_lijst(&lijst).len();

        // sneltoetsen (niet als je aan het typen bent of er een vraag openstaat)
        let mut doe: Option<Doe> = None;
        let mut naar: Option<PathBuf> = None;
        let mut tab_actie: Option<(usize, bool)> = None; // (index, nieuw?)  nieuw=false + index = sluiten; wissel via tab_kies
        let mut tab_kies: Option<usize> = None;
        if self.dialoog.is_none() && !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                if i.key_pressed(egui::Key::Delete) { doe = Some(Doe::Verwijder); }
                if i.key_pressed(egui::Key::F2) { doe = Some(Doe::Hernoem); }
                if i.modifiers.command && i.key_pressed(egui::Key::A) { doe = Some(Doe::Alles); }
                if i.key_pressed(egui::Key::Enter) { doe = Some(Doe::Open); }
                if i.key_pressed(egui::Key::Backspace) { if let Some(p) = self.terug.last() { naar = Some(p.clone()); } }
                for e in &i.events {
                    match e { egui::Event::Copy => doe = Some(Doe::Kopie), egui::Event::Cut => doe = Some(Doe::Knip), _ => {} }
                }
                if i.key_pressed(egui::Key::F5) { doe = Some(Doe::Ververs); }
                if i.modifiers.command && i.key_pressed(egui::Key::T) { tab_actie = Some((0, true)); }
                if i.modifiers.command && i.key_pressed(egui::Key::W) { tab_actie = Some((usize::MAX, false)); }
            });
            // Ctrl + V: egui ziet geen bestanden op het klembord, dus zelf de toetsen bekijken
            let v_nu = ctx.input(|i| i.focused && i.modifiers.command) && win::toets(0x56);
            if v_nu && !self.v_was { doe = Some(Doe::Plak(None)); }
            self.v_was = v_nu;
            if naar.is_some() { self.terug.pop(); }
        }

        // schijven af en toe opnieuw bekijken (USB-stick erin of eruit)
        if self.schijf_tijd.elapsed().as_secs() >= 4 { self.schijven = schijf_plekken(); self.schijf_tijd = Instant::now(); }
        ctx.request_repaint_after(std::time::Duration::from_secs(4));

        // ---- links: vaste plekken ----
        let mut weg: Option<usize> = None;
        self.plek_vakken.clear();
        egui::SidePanel::left("plekken").resizable(false).exact_width(230.0)
            .frame(egui::Frame::new().fill(VAK).inner_margin(14.0)).show(ctx, |ui| {
            ui.label(egui::RichText::new("DraveVerkenner").size(24.0).strong().color(ACCENT));
            ui.label(egui::RichText::new(t("Snel kijken, zoeken en ordenen.", "Look, search and organise, fast.")).size(14.0).color(ZACHT));
            ui.add_space(10.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - 52.0).show(ui, |ui| {
                let kopje = |ui: &mut egui::Ui, s: &str| { ui.add_space(6.0); ui.label(egui::RichText::new(s).size(15.0).strong().color(ZACHT)); ui.add_space(2.0); };
                kopje(ui, t("SNEL NAAR", "QUICK ACCESS"));
                for (naam, p) in self.plekken.clone() {
                    let r = Self::knop(ui, &naam, self.map == p, 196.0);
                    self.plek_vakken.push((r.rect, p.clone()));
                    if r.clicked() { self.terug.push(self.map.clone()); naar = Some(p); }
                    ui.add_space(3.0);
                }
                kopje(ui, t("MIJN PLEKKEN", "MY PLACES"));
                for (i, (naam, p)) in self.eigen.clone().into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        let r = Self::knop(ui, &naam, self.map == p, 152.0);
                        self.plek_vakken.push((r.rect, p.clone()));
                        if r.clicked() { self.terug.push(self.map.clone()); naar = Some(p.clone()); }
                        let x = ui.add(egui::Button::new(egui::RichText::new("×").size(22.0).color(ZACHT)).fill(VAK).min_size(egui::vec2(36.0, 40.0)))
                            .on_hover_text(t("Weghalen uit dit lijstje (de map zelf blijft)", "Remove from this list (the folder stays)"));
                        if x.clicked() { weg = Some(i); }
                    });
                    ui.add_space(3.0);
                }
                let vast = self.eigen.iter().any(|(_, q)| q == &self.map);
                if ui.add_enabled(!vast && self.tocht.is_none(), egui::Button::new(egui::RichText::new(t("+ Deze map vastzetten", "+ Pin this folder")).size(16.0).color(ACCENT))
                    .fill(VAK).stroke(egui::Stroke::new(1.0, RAND)).corner_radius(10.0).min_size(egui::vec2(196.0, 36.0))).clicked() {
                    self.dialoog = Some(Dialoog::PlekNaam { pad: self.map.clone(), naam: naam_van(&self.map), eerste: true });
                }
                kopje(ui, t("SCHIJVEN", "DRIVES"));
                for (naam, p) in self.schijven.clone() {
                    let r = Self::knop(ui, &naam, self.map == p, 196.0);
                    self.plek_vakken.push((r.rect, p.clone()));
                    if r.clicked() { self.terug.push(self.map.clone()); naar = Some(p); }
                    ui.add_space(3.0);
                }
            });
            ui.add_space(6.0);
            if ui.add(egui::Button::new(egui::RichText::new(t("Over en doneren", "About and donate")).size(17.0).color(ACHTER))
                .fill(ACCENT).corner_radius(10.0).min_size(egui::vec2(196.0, 40.0))).clicked() { self.dialoog = Some(Dialoog::Over); }
        });
        if let Some(i) = weg {
            let (n, _) = self.eigen.remove(i); bewaar_eigen(&self.eigen);
            self.meld(format!("{} {}", t("Weggehaald uit het lijstje:", "Removed from the list:"), n));
        }

        // ---- onder: meldingen en voortgang ----
        if let Some((k, kopie)) = &self.klus {
            let s = format!("{} {} / {}", if *kopie { t("Bezig met kopiëren...", "Copying...") } else { t("Bezig met verplaatsen...", "Moving...") },
                            k.gedaan.load(Ordering::Relaxed), k.totaal);
            egui::TopBottomPanel::bottom("melding").frame(egui::Frame::new().fill(VAK2).inner_margin(10.0)).show(ctx, |ui| {
                ui.label(egui::RichText::new(s).size(18.0).color(ACCENT));
            });
        } else if let Some((m, sinds)) = &self.melding {
            if sinds.elapsed().as_secs() < 8 {
                let m = m.clone();
                egui::TopBottomPanel::bottom("melding").frame(egui::Frame::new().fill(VAK2).inner_margin(10.0)).show(ctx, |ui| {
                    ui.label(egui::RichText::new(format!("✔  {}", m)).size(18.0).color(TEKST));
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }

        // ---- rechts: voorbeeldscherm ----
        egui::SidePanel::right("voorbeeld").resizable(true).default_width(420.0).min_width(260.0)
            .frame(egui::Frame::new().fill(VAK).inner_margin(14.0)).show(ctx, |ui| {
            ui.label(egui::RichText::new(t("Voorbeeld", "Preview")).size(22.0).strong().color(ACCENT));
            ui.add_space(6.0);
            if aantal > 1 {
                ui.label(egui::RichText::new(format!("{} {}", aantal, t("dingen gekozen.", "items selected."))).size(19.0).strong().color(TEKST));
                ui.label(egui::RichText::new(t("Gebruik de knoppen boven de lijst, of klik met rechts.", "Use the buttons above the list, or right-click.")).size(16.0).color(ZACHT));
                return;
            }
            let item = self.gekozen.as_ref().and_then(|g| lijst.iter().find(|i| &i.pad == g).cloned());
            let Some(it) = item else {
                ui.label(egui::RichText::new(t("Klik een keer op een bestand om het hier te zien.\nDubbelklik om het te openen.\n\nMeer kiezen: klik de vakjes aan, sleep met de muis een kader, of Ctrl/Shift + klik.\n\nVerplaatsen: sleep wat je gekozen hebt naar een map (houd Ctrl vast om te kopiëren).\n\nKlik met rechts op een lege plek voor Nieuw en Plakken.",
                    "Click a file once to see it here.\nDouble-click to open it.\n\nSelect more: Ctrl + click or Shift + click.\n\nMove: drag what you selected onto a folder (hold Ctrl to copy).\n\nRight-click an empty spot for New and Paste.")).size(17.0).color(ZACHT));
                return;
            };
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(32.0, 30.0), egui::Sense::hover());
                teken_icoon(ui.painter(), r, &it);
                ui.label(egui::RichText::new(&it.naam).size(19.0).strong().color(TEKST));
            });
            let mut info = datum(it.datum);
            if !it.map { info = format!("{}   ·   {}", grootte(it.grootte), info); }
            ui.label(egui::RichText::new(info).size(15.0).color(ZACHT));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if Self::knop(ui, if it.map { t("Open map", "Open folder") } else { t("Openen", "Open") }, true, 120.0).clicked() {
                    if it.map { self.terug.push(self.map.clone()); naar = Some(it.pad.clone()); } else { open(&it.pad); }
                }
                if Self::knop(ui, t("Toon in Windows", "Show in Windows"), false, 150.0).clicked() { wijs_aan(&it.pad); }
            });
            ui.add_space(8.0);
            match &self.voorbeeld {
                Voorbeeld::Plaatje(_, tex, echt) => {
                    ui.label(egui::RichText::new(format!("{} x {} {}", echt[0], echt[1], t("pixels", "pixels"))).size(14.0).color(ZACHT));
                    let ruimte = ui.available_size() - egui::vec2(0.0, 6.0);
                    ui.add(egui::Image::new(egui::load::SizedTexture::from_handle(tex)).max_size(ruimte).maintain_aspect_ratio(true));
                }
                Voorbeeld::Tekst(_, s, meer) => {
                    if *meer { ui.label(egui::RichText::new(t("(alleen het begin: 64 KB)", "(only the start: 64 KB)")).size(14.0).color(ZACHT)); }
                    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                        ui.label(egui::RichText::new(s.as_str()).monospace().size(14.0).color(TEKST));
                    });
                }
                Voorbeeld::Laden(_) => { ui.label(egui::RichText::new(t("Even laden...", "Loading...")).size(17.0).color(ZACHT)); }
                Voorbeeld::Fout(_, e) => { ui.label(egui::RichText::new(format!("{} {}", t("Kan dit niet tonen:", "Cannot show this:"), e)).size(16.0).color(ZACHT)); }
                Voorbeeld::Info(_) | Voorbeeld::Leeg => {
                    let s = if it.map { t("Dit is een map. Dubbelklik om erin te gaan.", "This is a folder. Double-click to go in.") }
                            else { t("Van dit soort bestand kan ik geen voorbeeld laten zien. Dubbelklik om het te openen.",
                                     "No preview for this kind of file. Double-click to open it.") };
                    ui.label(egui::RichText::new(s).size(16.0).color(ZACHT));
                }
            }
        });

        // ---- midden ----
        let mut klik: Option<(usize, bool, bool, bool)> = None; // (index, dubbel, rechts, vinkje)
        let mut rijen: Vec<(usize, egui::Rect)> = vec![];
        let mut sleep_start: Option<egui::Pos2> = None;
        let mut sleep_items = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(ACHTER).inner_margin(14.0)).show(ctx, |ui| {
            // ---- tabbladen ----
            ui.horizontal_wrapped(|ui| {
                let n = self.tabs.len();
                for i in 0..n {
                    let m = if i == self.actief { self.map.clone() } else { self.tabs[i].0.clone() };
                    let mut naam = naam_van(&m); if naam.is_empty() { naam = m.display().to_string(); }
                    let naam: String = if naam.chars().count() > 22 { naam.chars().take(21).collect::<String>() + "…" } else { naam };
                    let aan = i == self.actief;
                    let r = ui.add(egui::Button::new(egui::RichText::new(naam).size(16.0).color(if aan { ACHTER } else { TEKST }))
                        .fill(if aan { ACCENT } else { VAK2 }).corner_radius(8.0).min_size(egui::vec2(0.0, 32.0)))
                        .on_hover_text(m.display().to_string());
                    self.plek_vakken.push((r.rect, m.clone()));
                    if r.clicked() { tab_kies = Some(i); }
                    if r.middle_clicked() && n > 1 { tab_actie = Some((i, false)); }
                    if n > 1 && ui.add(egui::Button::new(egui::RichText::new("×").size(18.0).color(ZACHT)).fill(ACHTER).min_size(egui::vec2(26.0, 32.0)))
                        .on_hover_text(t("Tabblad sluiten (Ctrl + W)", "Close tab (Ctrl + W)")).clicked() { tab_actie = Some((i, false)); }
                    ui.add_space(4.0);
                }
                if ui.add(egui::Button::new(egui::RichText::new(t("+ Tabblad", "+ Tab")).size(16.0).color(ACCENT)).fill(ACHTER)
                    .stroke(egui::Stroke::new(1.0_f32, RAND)).corner_radius(8.0).min_size(egui::vec2(0.0, 32.0)))
                    .on_hover_text(t("Nieuw tabblad (Ctrl + T). Sleep bestanden op een tabblad om ze daarheen te verplaatsen.", "New tab (Ctrl + T). Drag files onto a tab to move them there.")).clicked() { tab_actie = Some((0, true)); }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let heeft_terug = !self.terug.is_empty();
                if ui.add_enabled(heeft_terug, egui::Button::new(egui::RichText::new(t("◀ Terug", "◀ Back")).size(18.0).color(TEKST))
                    .fill(VAK2).corner_radius(10.0).min_size(egui::vec2(110.0, 40.0))).clicked() {
                    if let Some(p) = self.terug.pop() { naar = Some(p); }
                }
                let ouder = self.map.parent().map(|p| p.to_path_buf());
                if ui.add_enabled(ouder.is_some(), egui::Button::new(egui::RichText::new(t("⬆ Omhoog", "⬆ Up")).size(18.0).color(TEKST))
                    .fill(VAK2).corner_radius(10.0).min_size(egui::vec2(120.0, 40.0))).clicked() {
                    if let Some(p) = ouder { self.terug.push(self.map.clone()); naar = Some(p); }
                }
                let veld = ui.add(egui::TextEdit::singleline(&mut self.adres).font(egui::FontId::proportional(18.0)).desired_width(f32::INFINITY));
                if veld.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let p = PathBuf::from(self.adres.trim());
                    if p.is_dir() { self.terug.push(self.map.clone()); naar = Some(p); }
                    else if p.is_file() { open(&p); }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let veld = ui.add(egui::TextEdit::singleline(&mut self.woord)
                    .hint_text(t("Zoek in deze map (en alles eronder)...", "Search this folder (and everything below)..."))
                    .font(egui::FontId::proportional(20.0)).desired_width(ui.available_width() - 320.0));
                let mut z = veld.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if Self::knop(ui, t("🔍 Zoeken", "🔍 Search"), true, 130.0).clicked() { z = true; }
                if self.tocht.is_some() && Self::knop(ui, if zoek_bezig { t("✖ Stop", "✖ Stop") } else { t("✖ Sluit zoeken", "✖ Close search") }, false, 110.0).clicked() {
                    if let Some(t) = &self.tocht { t.stop.store(true, Ordering::Relaxed); }
                    self.tocht = None; self.woord.clear(); self.selectie.clear();
                }
                if z { self.selectie.clear(); self.gekozen = None; self.voorbeeld = Voorbeeld::Leeg; self.zoeken(); }
            });
            ui.add_space(8.0);
            // knoppenbalk om te ordenen
            ui.horizontal_wrapped(|ui| {
                if Self::knop_aan(ui, t("➕ Nieuwe map", "➕ New folder"), self.tocht.is_none()) { doe = Some(Doe::NieuweMap); }
                if Self::knop_aan(ui, t("✏ Naam wijzigen", "✏ Rename"), aantal == 1) { doe = Some(Doe::Hernoem); }
                if Self::knop_aan(ui, t("➡ Verplaatsen naar...", "➡ Move to..."), aantal > 0) { doe = Some(Doe::Verplaats); }
                if Self::knop_aan(ui, t("📋 Kopiëren naar...", "📋 Copy to..."), aantal > 0) { doe = Some(Doe::Kopieer); }
                if Self::knop_aan(ui, t("🗑 Verwijderen", "🗑 Delete"), aantal > 0) { doe = Some(Doe::Verwijder); }
                if Self::knop_aan(ui, t("Alles kiezen", "Select all"), !lijst.is_empty()) { doe = Some(Doe::Alles); }
            });
            ui.add_space(6.0);
            let mut kopregel = kop.clone();
            if aantal > 0 { kopregel = format!("{}   ·   {} {}", kop, aantal, t("gekozen", "selected")); }
            ui.label(egui::RichText::new(kopregel).size(16.0).color(ACCENT));
            ui.add_space(4.0);
            let zoekmodus = self.tocht.is_some();
            let mut menu: Option<Doe> = None;
            // de lege plek in de lijst: rechtsklik = Nieuw / Plakken, gewone klik = niets meer gekozen
            let vlak = ui.available_rect_before_wrap();
            let achter = ui.interact(vlak, egui::Id::new("lijst_achter"), egui::Sense::click());
            let soorten: Vec<String> = self.soorten.iter().map(|s| s.naam.clone()).collect();
            egui::ScrollArea::vertical().auto_shrink([false, false]).drag_to_scroll(false).show_rows(ui, 36.0, lijst.len(), |ui, rij| {
                for idx in rij {
                    let it = &lijst[idx];
                    let aan = self.selectie.contains(&it.pad);
                    let rechts = if it.map { datum(it.datum) } else { format!("{}   {}", grootte(it.grootte), datum(it.datum)) };
                    let naam = if zoekmodus {
                        format!("{}   —   {}", it.naam, it.pad.parent().map(|p| p.display().to_string()).unwrap_or_default())
                    } else { it.naam.clone() };
                    let breed = ui.available_width();
                    let (rect, r) = ui.allocate_exact_size(egui::vec2(breed, 34.0), egui::Sense::click_and_drag());
                    rijen.push((idx, rect));
                    if r.drag_started() {
                        let oorsprong = ui.input(|i| i.pointer.press_origin());
                        let op_vakje = oorsprong.map(|p| egui::Rect::from_center_size(rect.left_center() + egui::vec2(20.0, 0.0), egui::vec2(34.0, 34.0)).contains(p)).unwrap_or(false);
                        // al gekozen = verslepen naar een map; anders een kader trekken om te kiezen
                        if aan && !op_vakje { sleep_items = true; } else { sleep_start = oorsprong.or(r.interact_pointer_pos()); }
                    }
                    let kleur = if aan { VAK2 } else if r.hovered() { VAK } else { ACHTER };
                    ui.painter().rect(rect, 6.0, kleur, if aan { egui::Stroke::new(1.5_f32, ACCENT) } else { egui::Stroke::NONE }, egui::StrokeKind::Inside);
                    // aanklikvakje
                    let vak = egui::Rect::from_center_size(rect.left_center() + egui::vec2(20.0, 0.0), egui::vec2(22.0, 22.0));
                    if aan {
                        ui.painter().rect_filled(vak, 5.0, ACCENT);
                        ui.painter().line_segment([vak.left_center() + egui::vec2(5.0, 0.0), vak.center_bottom() + egui::vec2(-1.0, -5.0)], egui::Stroke::new(3.0_f32, ACHTER));
                        ui.painter().line_segment([vak.center_bottom() + egui::vec2(-1.0, -5.0), vak.right_top() + egui::vec2(-5.0, 5.0)], egui::Stroke::new(3.0_f32, ACHTER));
                    } else {
                        ui.painter().rect_stroke(vak, 5.0, egui::Stroke::new(2.0_f32, if r.hovered() { ACCENT } else { RAND }), egui::StrokeKind::Inside);
                    }
                    teken_icoon(ui.painter(), egui::Rect::from_center_size(rect.left_center() + egui::vec2(60.0, 0.0), egui::vec2(28.0, 26.0)), it);
                    let mid = rect.left_center() + egui::vec2(84.0, 0.0);
                    let tekstkleur = if it.map { ACCENT } else { TEKST };
                    let galley = ui.painter().layout(naam, egui::FontId::proportional(18.0), tekstkleur, breed - 260.0);
                    ui.painter().galley(egui::pos2(mid.x, mid.y - galley.size().y / 2.0), galley, tekstkleur);
                    ui.painter().text(rect.right_center() - egui::vec2(10.0, 0.0), egui::Align2::RIGHT_CENTER, rechts,
                        egui::FontId::proportional(15.0), ZACHT);
                    let op_vak = r.interact_pointer_pos().map(|p| vak.expand(6.0).contains(p)).unwrap_or(false);
                    if r.double_clicked() && !op_vak { klik = Some((idx, true, false, false)); }
                    else if r.clicked() { klik = Some((idx, false, false, op_vak)); }
                    else if r.secondary_clicked() { klik = Some((idx, false, true, false)); }
                    let is_map = it.map; let pad = it.pad.clone();
                    r.context_menu(|ui| {
                        ui.set_min_width(240.0);
                        let item = |ui: &mut egui::Ui, s: &str| ui.add(egui::Button::new(egui::RichText::new(s).size(17.0)).min_size(egui::vec2(230.0, 32.0))).clicked();
                        if item(ui, t("Openen", "Open")) { menu = Some(Doe::Open); ui.close(); }
                        ui.separator();
                        if item(ui, t("✂ Knippen        Ctrl+X", "✂ Cut        Ctrl+X")) { menu = Some(Doe::Knip); ui.close(); }
                        if item(ui, t("📄 Kopiëren      Ctrl+C", "📄 Copy       Ctrl+C")) { menu = Some(Doe::Kopie); ui.close(); }
                        if is_map && win::klembord_lees().is_some() && item(ui, t("📥 Plakken in deze map", "📥 Paste into this folder")) { menu = Some(Doe::Plak(Some(pad.clone()))); ui.close(); }
                        ui.separator();
                        if item(ui, t("✏ Naam wijzigen   F2", "✏ Rename   F2")) { menu = Some(Doe::Hernoem); ui.close(); }
                        if item(ui, t("➡ Verplaatsen naar...", "➡ Move to...")) { menu = Some(Doe::Verplaats); ui.close(); }
                        if item(ui, t("📋 Kopiëren naar...", "📋 Copy to...")) { menu = Some(Doe::Kopieer); ui.close(); }
                        if item(ui, t("🗑 Verwijderen     Del", "🗑 Delete     Del")) { menu = Some(Doe::Verwijder); ui.close(); }
                        ui.separator();
                        if item(ui, t("ℹ Eigenschappen", "ℹ Properties")) { menu = Some(Doe::Eigenschap(None)); ui.close(); }
                    });
                    ui.add_space(2.0);
                }
            });
            if achter.clicked() && self.sleep.is_none() { self.selectie.clear(); }
            achter.context_menu(|ui| {
                ui.set_min_width(240.0);
                let item = |ui: &mut egui::Ui, s: &str, mag: bool| ui.add_enabled(mag, egui::Button::new(egui::RichText::new(s).size(17.0)).min_size(egui::vec2(230.0, 32.0))).clicked();
                ui.add_enabled_ui(!zoekmodus, |ui| {
                    ui.menu_button(egui::RichText::new(t("➕ Nieuw", "➕ New")).size(17.0), |ui| {
                        ui.set_min_width(260.0);
                        if item(ui, t("📁 Map", "📁 Folder"), true) { menu = Some(Doe::NieuweMap); ui.close(); }
                        ui.separator();
                        for (i, n) in soorten.iter().enumerate() { if item(ui, n, true) { menu = Some(Doe::Nieuw(i)); ui.close(); } }
                    });
                });
                if item(ui, t("📥 Plakken        Ctrl+V", "📥 Paste       Ctrl+V"), !zoekmodus && win::klembord_lees().is_some()) { menu = Some(Doe::Plak(None)); ui.close(); }
                ui.separator();
                if item(ui, t("Alles kiezen     Ctrl+A", "Select all     Ctrl+A"), true) { menu = Some(Doe::Alles); ui.close(); }
                if item(ui, t("🔄 Vernieuwen      F5", "🔄 Refresh      F5"), true) { menu = Some(Doe::Ververs); ui.close(); }
                ui.separator();
                if item(ui, t("ℹ Eigenschappen van deze map", "ℹ Properties of this folder"), !zoekmodus) { menu = Some(Doe::Eigenschap(Some(self.map.clone()))); ui.close(); }
            });
            if menu.is_some() { doe = menu; }
        });

        // slepen met de muis: een kader trekken en alles wat erin valt kiezen
        if let Some(p) = sleep_start {
            let basis = if ctx.input(|i| i.modifiers.command) { self.selectie.clone() } else { Default::default() };
            self.sleep = Some((p, basis));
        }
        if let Some((start, basis)) = self.sleep.clone() {
            let (nu, los) = ctx.input(|i| (i.pointer.latest_pos(), !i.pointer.primary_down()));
            if let Some(nu) = nu {
                let kader = egui::Rect::from_two_pos(start, nu);
                let mut sel = basis.clone();
                for (idx, r) in &rijen { if r.min.y <= kader.max.y && r.max.y >= kader.min.y { sel.insert(lijst[*idx].pad.clone()); } }
                self.selectie = sel;
                let verf = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("kader")));
                verf.rect(kader, 4.0, egui::Color32::from_rgba_unmultiplied(0xb5, 0x9c, 0xff, 40), egui::Stroke::new(1.5_f32, ACCENT), egui::StrokeKind::Inside);
            }
            if los { self.sleep = None; } else { ctx.request_repaint(); }
        }

        // verslepen naar een map (in de lijst of links bij de plekken); Ctrl = kopiëren
        if sleep_items { self.slepen = Some(self.gekozen_lijst(&lijst)); }
        if let Some(paden) = self.slepen.clone() {
            let (pos, los, ctrl) = ctx.input(|i| (i.pointer.latest_pos(), !i.pointer.primary_down(), i.modifiers.command));
            let mut doel: Option<(egui::Rect, PathBuf)> = None;
            if let Some(p) = pos {
                for (idx, r) in &rijen {
                    let it = &lijst[*idx];
                    if it.map && r.contains(p) && !paden.contains(&it.pad) { doel = Some((*r, it.pad.clone())); }
                }
                if doel.is_none() { for (r, q) in &self.plek_vakken { if r.contains(p) { doel = Some((*r, q.clone())); } } }
                let verf = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("slepen")));
                if let Some((r, _)) = &doel { verf.rect_stroke(r.expand(2.0), 8.0, egui::Stroke::new(3.0_f32, ACCENT), egui::StrokeKind::Outside); }
                let wat = if paden.len() == 1 { naam_van(&paden[0]) } else { format!("{} {}", paden.len(), t("dingen", "items")) };
                let label = match &doel {
                    Some((_, q)) => format!("{} {}  →  {}", if ctrl { t("Kopiëren:", "Copy:") } else { t("Verplaatsen:", "Move:") }, wat,
                                            if naam_van(q).is_empty() { q.display().to_string() } else { naam_van(q) }),
                    None => format!("{}   ({})", wat, t("laat los op een map; Ctrl = kopiëren", "drop on a folder; Ctrl = copy")),
                };
                let g = verf.layout_no_wrap(label, egui::FontId::proportional(17.0), TEKST);
                let vak = egui::Rect::from_min_size(p + egui::vec2(18.0, 14.0), g.size() + egui::vec2(20.0, 12.0));
                verf.rect(vak, 8.0, VAK2, egui::Stroke::new(1.5_f32, ACCENT), egui::StrokeKind::Inside);
                verf.galley(vak.min + egui::vec2(10.0, 6.0), g, TEKST);
            }
            if los {
                self.slepen = None;
                if let Some((_, q)) = doel { self.naar_map(paden, q, ctrl); }
            } else { ctx.request_repaint(); }
        }

        // klikken verwerken: gewoon = alleen deze, Ctrl = erbij/eraf, Shift = van-tot, rechts = (erbij) kiezen voor het menu
        if let Some((idx, dubbel, rechts, vinkje)) = klik {
            let it = lijst[idx].clone();
            let m = ctx.input(|i| i.modifiers);
            if dubbel {
                if it.map { self.terug.push(self.map.clone()); naar = Some(it.pad.clone()); } else { open(&it.pad); }
            } else if rechts {
                if !self.selectie.contains(&it.pad) { self.selectie.clear(); self.selectie.insert(it.pad.clone()); self.anker = Some(idx); self.kies(&it, ctx); }
            } else if vinkje {
                // het vakje werkt als aan/uit, net als Ctrl + klik
                if !self.selectie.remove(&it.pad) { self.selectie.insert(it.pad.clone()); }
                self.anker = Some(idx);
                self.kies(&it, ctx);
            } else if m.shift && self.anker.is_some() {
                let a = self.anker.unwrap().min(lijst.len().saturating_sub(1));
                let (van, tot) = if a <= idx { (a, idx) } else { (idx, a) };
                if !m.command { self.selectie.clear(); }
                for i in van..=tot { self.selectie.insert(lijst[i].pad.clone()); }
                self.kies(&it, ctx);
            } else if m.command {
                if !self.selectie.remove(&it.pad) { self.selectie.insert(it.pad.clone()); }
                self.anker = Some(idx);
                self.kies(&it, ctx);
            } else {
                self.selectie.clear(); self.selectie.insert(it.pad.clone()); self.anker = Some(idx);
                self.kies(&it, ctx);
            }
        }
        // bestanden van buiten (Windows Verkenner, bureaublad) hierin laten vallen: zoals Windows: zelfde schijf = verplaatsen, andere schijf = kopiëren, Ctrl = kopiëren
        let (gevallen, ctrl_nu) = ctx.input(|i| (i.raw.dropped_files.clone(), i.modifiers.command));
        let van_buiten: Vec<PathBuf> = gevallen.iter().filter_map(|f| f.path.clone()).collect();
        if !van_buiten.is_empty() && self.tocht.is_none() && self.dialoog.is_none() {
            let schijf = |p: &Path| p.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
            let kopie = ctrl_nu || van_buiten.iter().any(|p| schijf(p) != schijf(&self.map));
            let doel = self.map.clone();
            self.naar_map(van_buiten, doel, kopie);
        }

        if let Some(i) = tab_kies { self.naar_tab(i); }
        if let Some((i, nieuw)) = tab_actie {
            if nieuw { self.nieuwe_tab(); } else { let i = if i == usize::MAX { self.actief } else { i }; self.sluit_tab(i); }
        }
        if let Some(d) = doe { self.doe(d, &lijst); }
        if let Some(p) = naar { self.ga_naar(p, false); }
        self.toon_dialoog(ctx);
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--zelftest") {
        // test zonder venster in <exe-map>\cache\zelftest (eigen testbestanden, daarna weer opgeruimd)
        let hier = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default();
        let w = hier.join("cache").join("zelftest");
        let _ = std::fs::remove_dir_all(&w);
        let mut uit = Vec::<String>::new();
        let mut ok = |naam: &str, goed: bool| uit.push(format!("{} {}", if goed { "OK  " } else { "FOUT" }, naam));
        let a = w.join("a"); let b = w.join("b");
        std::fs::create_dir_all(a.join("sub")).unwrap(); std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("een.txt"), "1").unwrap(); std::fs::write(a.join("twee.txt"), "2").unwrap();
        std::fs::write(a.join("sub").join("diep.txt"), "3").unwrap(); std::fs::write(b.join("een.txt"), "oud").unwrap();
        ok("map lezen", lees_map(&a).map(|v| v.len() == 3).unwrap_or(false));
        let k = Arc::new(Klus { totaal: 2, ..Default::default() });
        doe_klus(vec![a.join("een.txt"), a.join("sub")], b.clone(), true, BijDubbel::BeideHouden, k.clone());
        ok("kopieren + beide houden", b.join("een (2).txt").exists() && b.join("sub").join("diep.txt").exists() && a.join("een.txt").exists()
            && std::fs::read_to_string(b.join("een.txt")).unwrap() == "oud");
        let k = Arc::new(Klus { totaal: 1, ..Default::default() });
        doe_klus(vec![a.join("een.txt")], b.clone(), false, BijDubbel::Overslaan, k.clone());
        ok("verplaatsen + overslaan", a.join("een.txt").exists() && k.overgeslagen.load(Ordering::Relaxed) == 1);
        let k = Arc::new(Klus { totaal: 1, ..Default::default() });
        doe_klus(vec![a.join("twee.txt")], b.clone(), false, BijDubbel::BeideHouden, k.clone());
        ok("verplaatsen", !a.join("twee.txt").exists() && b.join("twee.txt").exists());
        let k = Arc::new(Klus { totaal: 1, ..Default::default() });
        doe_klus(vec![w.join("a")], a.join("sub"), false, BijDubbel::BeideHouden, k.clone());
        ok("map niet in zichzelf", a.exists() && k.fouten.lock().unwrap().len() == 1);
        let k = Arc::new(Klus { totaal: 1, ..Default::default() });
        doe_klus(vec![a.join("een.txt")], a.clone(), true, BijDubbel::Overslaan, k.clone());
        ok("kopie in zelfde map = (2)", a.join("een (2).txt").exists());
        ok("naam wijzigen", std::fs::rename(a.join("een (2).txt"), a.join("nieuw.txt")).is_ok() && a.join("nieuw.txt").exists());
        ok("nieuwe map", std::fs::create_dir(a.join("Nieuwe map")).is_ok());
        ok("uniek", uniek(&b, "een.txt") == b.join("een (3).txt"));
        ok("bekende mappen (bureaublad enz.)", !snelle_plekken().is_empty());
        ok("schijven gevonden", !schijf_plekken().is_empty());
        let _ = std::fs::remove_dir_all(&w);
        let _ = std::fs::write(hier.join("cache").join("zelftest.txt"), uit.join("\n") + "\n");
        return Ok(());
    }
    let icoon_ = image::load_from_memory(include_bytes!("../icon.png")).ok().map(|i| {
        let i = i.to_rgba8(); let (w, h) = i.dimensions();
        egui::IconData { rgba: i.into_raw(), width: w, height: h }
    });
    let mut v = egui::ViewportBuilder::default().with_title("DraveVerkenner").with_inner_size([1400.0, 860.0]).with_min_inner_size([980.0, 560.0]).with_drag_and_drop(true);
    if let Some(i) = icoon_ { v = v.with_icon(i); }
    eframe::run_native("DraveVerkenner", eframe::NativeOptions { viewport: v, ..Default::default() },
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(App::new()))
        }))
}
