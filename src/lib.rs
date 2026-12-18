//! alienkb (biblioteca) - controla a iluminacao do teclado Cherry mecanico do Alienware x17 R1
//! (controlador ITE/Darfon, VID 0x0D62 PID 0xCABC) sem depender do AWCC.
//!
//! Protocolo extraido do DARFON.Core.dll do proprio AWCC:
//!   feature report de 64 bytes na colecao HID UsagePage 0xFF89 / Usage 0xCC
//!   CC 93           -> pede o estado/cor atual (le com GetFeature)
//!   CC 8B 01 <b>    -> brilho global (0..=255)
//!   CC 88 .. [10]=R [11]=G [12]=B -> cor de fundo
//! Nenhum comando de firmware e enviado.

use std::ffi::c_void;
use std::ptr::null_mut;

pub type Handle = *mut c_void;
pub const INVALID: Handle = -1isize as Handle;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid { d1: u32, d2: u16, d3: u16, d4: [u8; 8] }

#[repr(C)]
struct SpDevIfData { cb_size: u32, class_guid: Guid, flags: u32, reserved: usize }

#[repr(C)]
#[derive(Default)]
struct HidpCaps {
    usage: u16, usage_page: u16, in_len: u16, out_len: u16, feat_len: u16,
    reserved: [u16; 17], rest: [u16; 10],
}

#[link(name = "hid")]
unsafe extern "system" {
    fn HidD_GetHidGuid(g: *mut Guid);
    fn HidD_GetPreparsedData(h: Handle, p: *mut isize) -> u8;
    fn HidD_FreePreparsedData(p: isize) -> u8;
    fn HidP_GetCaps(p: isize, c: *mut HidpCaps) -> i32;
    fn HidD_SetFeature(h: Handle, buf: *mut c_void, len: u32) -> u8;
    fn HidD_GetFeature(h: Handle, buf: *mut c_void, len: u32) -> u8;
    fn HidD_SetOutputReport(h: Handle, buf: *mut c_void, len: u32) -> u8;
    fn HidD_GetInputReport(h: Handle, buf: *mut c_void, len: u32) -> u8;
}
#[link(name = "setupapi")]
unsafe extern "system" {
    fn SetupDiGetClassDevsW(g: *const Guid, e: *const u16, w: Handle, f: u32) -> Handle;
    fn SetupDiEnumDeviceInterfaces(s: Handle, d: *mut c_void, g: *const Guid, i: u32, o: *mut SpDevIfData) -> i32;
    fn SetupDiGetDeviceInterfaceDetailW(s: Handle, d: *mut SpDevIfData, det: *mut u8, size: u32, req: *mut u32, info: *mut c_void) -> i32;
    fn SetupDiDestroyDeviceInfoList(s: Handle) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileW(n: *const u16, a: u32, s: u32, sa: *mut c_void, c: u32, f: u32, t: Handle) -> Handle;
    fn CloseHandle(h: Handle) -> i32;
    fn GetLastError() -> u32;
}

pub const REPORT_LEN: usize = 64;

pub struct Dev { pub h: Handle, pub path: String }
impl Drop for Dev { fn drop(&mut self) { unsafe { CloseHandle(self.h); } } }

/// Procura a colecao FF89:CC do teclado Cherry (0D62:CABC).
pub fn open_keyboard() -> Result<Dev, String> { open_hid("vid_0d62&pid_cabc", 0xFF89, 0xCC) }

/// Controlador central AlienFX/ELC (187C:0550), colecao FF00:01, relatorios de 34 bytes.
pub fn open_central() -> Result<Dev, String> { open_hid("vid_187c&pid_0550", 0xFF00, 0x01) }

pub fn open_hid(id: &str, page: u16, usage: u16) -> Result<Dev, String> {
    unsafe {
        let mut g = Guid { d1: 0, d2: 0, d3: 0, d4: [0; 8] };
        HidD_GetHidGuid(&mut g);
        let set = SetupDiGetClassDevsW(&g, null_mut(), null_mut(), 0x02 | 0x10); // PRESENT | DEVICEINTERFACE
        if set == INVALID { return Err("SetupDiGetClassDevs falhou".into()); }
        let mut found = None;
        let mut i = 0;
        loop {
            let mut ifd = SpDevIfData { cb_size: std::mem::size_of::<SpDevIfData>() as u32, class_guid: g, flags: 0, reserved: 0 };
            if SetupDiEnumDeviceInterfaces(set, null_mut(), &g, i, &mut ifd) == 0 { break; }
            i += 1;
            let mut req = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &mut ifd, null_mut(), 0, &mut req, null_mut());
            let mut buf = vec![0u8; req as usize + 8];
            // cbSize da estrutura SP_DEVICE_INTERFACE_DETAIL_DATA_W em x64 = 8
            *(buf.as_mut_ptr() as *mut u32) = 8;
            if SetupDiGetDeviceInterfaceDetailW(set, &mut ifd, buf.as_mut_ptr(), req, null_mut(), null_mut()) == 0 { continue; }
            let wide: Vec<u16> = buf[4..req as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
            let path = String::from_utf16_lossy(&wide);
            if !path.to_lowercase().contains(id) { continue; }
            let mut wpath = wide.clone(); wpath.push(0);
            let h = CreateFileW(wpath.as_ptr(), 0xC000_0000, 3, null_mut(), 3, 0, null_mut()); // RW, share RW, OPEN_EXISTING
            if h == INVALID { continue; }
            let mut pp = 0isize;
            let mut caps = HidpCaps::default();
            let ok = HidD_GetPreparsedData(h, &mut pp) != 0 && { let r = HidP_GetCaps(pp, &mut caps); HidD_FreePreparsedData(pp); r == 0x0011_0000 };
            if ok && caps.usage_page == page && caps.usage == usage {
                found = Some(Dev { h, path });
                break;
            }
            CloseHandle(h);
        }
        SetupDiDestroyDeviceInfoList(set);
        found.ok_or_else(|| format!("dispositivo {id} (colecao {page:04X}:{usage:02X}) nao encontrado"))
    }
}

pub fn set_feature(d: &Dev, mut r: [u8; REPORT_LEN]) -> Result<(), String> {
    let ok = unsafe { HidD_SetFeature(d.h, r.as_mut_ptr() as *mut c_void, REPORT_LEN as u32) };
    if ok == 0 { Err(format!("SetFeature {:02X} {:02X} falhou (erro {})", r[0], r[1], unsafe { GetLastError() })) } else { Ok(()) }
}

pub fn get_feature(d: &Dev) -> Result<[u8; REPORT_LEN], String> {
    let mut r = [0u8; REPORT_LEN];
    r[0] = 0xCC;
    let ok = unsafe { HidD_GetFeature(d.h, r.as_mut_ptr() as *mut c_void, REPORT_LEN as u32) };
    if ok == 0 { Err(format!("GetFeature falhou (erro {})", unsafe { GetLastError() })) } else { Ok(r) }
}

pub fn cmd(op: u8) -> [u8; REPORT_LEN] { let mut r = [0u8; REPORT_LEN]; r[0] = 0xCC; r[1] = op; r }

pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{:02X}", x)).collect::<Vec<_>>().join(" ") }

pub fn status(d: &Dev) -> Result<(), String> {
    for op in [0x93u8, 0x94] {
        set_feature(d, cmd(op))?;
        std::thread::sleep(std::time::Duration::from_millis(100));
        let r = get_feature(d)?;
        println!("CC {:02X} -> {}", op, hex(&r[..24]));
    }
    Ok(())
}

pub fn brightness(d: &Dev, pct: u32) -> Result<(), String> {
    let mut v = (pct.min(100) * 255 / 100) as u8;
    if v == 0xFE { v = 0xFF; }
    let mut r = cmd(0x8B);
    r[2] = 0x01;
    r[3] = v;
    set_feature(d, r)
}

pub fn color(d: &Dev, rr: u8, g: u8, b: u8) -> Result<(), String> {
    let mut r = cmd(0x88);
    r[10] = rr; r[11] = g; r[12] = b;
    set_feature(d, r)
}

// ---------- controlador central ELC (187C:0550) ----------
pub const ELC_LEN: usize = 34;

/// Envia um pacote ELC (output report) e le a resposta (input report), como o AFX_Comm20 do AWCC.
pub fn elc(d: &Dev, mut pkt: [u8; ELC_LEN]) -> Result<[u8; ELC_LEN], String> {
    unsafe {
        if HidD_SetOutputReport(d.h, pkt.as_mut_ptr() as *mut c_void, ELC_LEN as u32) == 0 {
            return Err(format!("SetOutputReport {:02X} {:02X} falhou (erro {})", pkt[1], pkt[2], GetLastError()));
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        let mut r = [0u8; ELC_LEN];
        if HidD_GetInputReport(d.h, r.as_mut_ptr() as *mut c_void, ELC_LEN as u32) == 0 {
            return Err(format!("GetInputReport falhou (erro {})", GetLastError()));
        }
        Ok(r)
    }
}

pub fn elc_pkt(bytes: &[u8]) -> [u8; ELC_LEN] { let mut p = [0u8; ELC_LEN]; p[..bytes.len()].copy_from_slice(bytes); p }

/// Quantidade de LEDs do controlador central (relatorio 2, byte 6).
pub fn elc_led_count(d: &Dev) -> Result<u8, String> { Ok(elc(d, elc_pkt(&[0x00, 0x03, 0x20, 0x02]))?[6]) }

pub fn central_status(d: &Dev) -> Result<(), String> {
    for n in [1u8, 2] {
        let r = elc(d, elc_pkt(&[0x00, 0x03, 0x20, n]))?;
        println!("ELC 20 {:02X} -> {}", n, hex(&r));
    }
    Ok(())
}

/// Sequencia do animationHelper do AWCC: 22/21 inicia (acao 1), 23 serie de LEDs,
/// 24 acao de cor, 22/21 termina e salva (acao 2).
pub fn power_anim(d: &Dev, id: u8, r: u8, g: u8, b: u8, leds: &[u8]) -> Result<(), String> {
    let ctl = if (91..=96).contains(&id) { 0x22 } else { 0x21 };
    let anim = |action: u8| elc_pkt(&[0x00, 0x03, ctl, 0x00, action, 0x00, id, 0x00, 0x00]);
    let show = |nome: &str, x: [u8; ELC_LEN]| println!("{nome:<10} -> {}", hex(&x[..12]));
    // alien-tools (SetPowerAction): remove a animacao antiga antes de criar a nova
    show("remove", elc(d, anim(4))?);
    show("inicia", elc(d, anim(1))?);
    let mut s = elc_pkt(&[0x00, 0x03, 0x23, 0x01, 0x00, leds.len() as u8]);
    s[6..6 + leds.len()].copy_from_slice(leds);
    show("serie", elc(d, s)?);
    // efeito 0 = cor fixa, duracao 0x07D0, tempo 0x00FA, depois R G B
    show("cor", elc(d, elc_pkt(&[0x00, 0x03, 0x24, 0x00, 0x07, 0xD0, 0x00, 0xFA, r, g, b]))?);
    show("salva", elc(d, anim(2))?);
    // e no fim manda tocar (21 00 05 FF FF)
    show("toca", elc(d, elc_pkt(&[0x00, 0x03, 0x21, 0x00, 0x05, 0xFF, 0xFF]))?);
    Ok(())
}

/// Cor fixa na central, como o SetMultiColor do alien-tools (T-Troll), API v4:
/// 21 04 FFFF remove animacoes, 21 01 FFFF nova, 27 cor (ate 26 LEDs), 21 03 FFFF finaliza e toca.
pub fn central_fixed(d: &Dev, r: u8, g: u8, b: u8, leds: &[u8]) -> Result<(), String> {
    let ctl = |t: u8| elc_pkt(&[0x00, 0x03, 0x21, 0x00, t, 0xFF, 0xFF]);
    elc(d, ctl(4))?;
    elc(d, ctl(1))?;
    for chunk in leds.chunks(26) {
        let mut p = elc_pkt(&[0x00, 0x03, 0x27, r, g, b, 0x00, chunk.len() as u8]);
        p[8..8 + chunk.len()].copy_from_slice(chunk);
        elc(d, p)?;
    }
    let x = elc(d, ctl(3))?;
    println!("ELC 21 03 -> {}", hex(&x[..12]));
    Ok(())
}

/// Cor por tecla (alien-tools, API v5): CC 8C 02 + blocos [indice+1, R, G, B] (ate 15), depois CC 8C 13.
pub fn key_colors(d: &Dev, keys: &[u8], r: u8, g: u8, b: u8) -> Result<(), String> {
    for chunk in keys.chunks(15) {
        let mut p = cmd(0x8C);
        p[2] = 0x02;
        for (i, k) in chunk.iter().enumerate() {
            let o = 4 + i * 4;
            p[o] = k + 1; p[o + 1] = r; p[o + 2] = g; p[o + 3] = b;
        }
        set_feature(d, p)?;
        pause(20)?;
    }
    let mut c = cmd(0x8C);
    c[2] = 0x13;
    set_feature(d, c)
}

/// SetDimLevel: 00 03 26 <nivel> 00 <n> <ids...>, ate 28 LEDs por pacote.
pub fn central_dim(d: &Dev, level: u8) -> Result<(), String> {
    let total = elc_led_count(d)?;
    if total == 0 { return Err("controlador informou 0 LEDs".into()); }
    println!("LEDs no controlador central: {total}");
    let ids: Vec<u8> = (0..total).collect();
    for chunk in ids.chunks(28) {
        let mut p = elc_pkt(&[0x00, 0x03, 0x26, level, 0x00, chunk.len() as u8]);
        p[6..6 + chunk.len()].copy_from_slice(chunk);
        let r = elc(d, p)?;
        println!("ELC 26 -> {}", hex(&r[..12]));
    }
    Ok(())
}

/// Byte 7 do efeito (PlayOnEvent). Padrao 0 = sempre; ALIENKB_EVENTO muda para testes.
pub fn event_byte() -> u8 { std::env::var("ALIENKB_EVENTO").ok().and_then(|v| v.parse().ok()).unwrap_or(0) }

pub fn pause(ms: u64) -> Result<(), String> { std::thread::sleep(std::time::Duration::from_millis(ms)); Ok(()) }

/// Efeito de cor fixa (SetBaseLightingEFFECT): tira o teclado do modo "parado" (CC 8C).
/// [2]=0 para cor fixa (efeito 4 no AWCC), 1 para os demais
/// [3]=velocidade+1 [6]=1 [7]=evento 1 [8]=loop [10..12]=cor1 [13..15]=cor2 [16]=1
pub fn static_effect(d: &Dev, rr: u8, g: u8, b: u8) -> Result<(), String> {
    let mut r = cmd(0x80);
    r[2] = 0x00; r[3] = 0x01; r[6] = 0x01; r[7] = event_byte(); r[8] = 0x01;
    r[10] = rr; r[11] = g; r[12] = b;
    r[13] = rr; r[14] = g; r[15] = b;
    r[16] = 0x01;
    set_feature(d, r)
}

/// Brilho por tecla de todas as teclas (ALLKeyPerLEDBriLevelcontrol): CC 83 38 9C <0..254>
pub fn key_brightness(d: &Dev, pct: u32) -> Result<(), String> {
    let mut r = cmd(0x83);
    r[2] = 0x38; r[3] = 0x9C; r[4] = (pct.min(100) * 0xFE / 100) as u8;
    set_feature(d, r)
}

pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let s = s.trim_start_matches('#');
    if s.len() != 6 { return None; }
    let p = |i| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some((p(0)?, p(2)?, p(4)?))
}

/// Liga ou apaga as duas controladoras de uma vez.
/// Ao acender, tambem fixa a cor da central (sem respiracao) e acende F1 e F12 na cor dada.
pub fn tudo(ligado: bool, (r, g, b): (u8, u8, u8)) -> Result<(), String> {
    let k = open_keyboard()?;
    let c = open_central()?;
    if ligado {
        brightness(&k, 100)?;
        pause(50)?;
        key_brightness(&k, 100)?;
        pause(50)?;
        // cor geral (efeito fixo) e depois tecla por tecla, para F1/F12 e qualquer tecla pintada antes
        static_effect(&k, r, g, b)?;
        pause(100)?;
        color(&k, r, g, b)?;
        key_colors(&k, &(0..=150).collect::<Vec<u8>>(), r, g, b)?;
        brightness(&k, 100)?;
        central_dim(&c, 0)?;
        // Os LEDs da central puxam para o azul: metade do azul iguala o tom do teclado (FF00FF -> FF0080).
        let cb = b / 2;
        central_fixed(&c, r, g, cb, &(1..20).collect::<Vec<u8>>())?;
        // botao de ligar: animacao "na tomada, carregada" (92)
        power_anim(&c, 92, r, g, cb, &[0])
    } else {
        brightness(&k, 0)?;
        pause(50)?;
        key_brightness(&k, 0)?;
        central_dim(&c, 100)
    }
}

// ---------- efeitos ----------

/// Efeitos do teclado (CC 80, tabela do alien-tools).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KbEffect { Fixo, Respiracao, Onda, OndaDupla, Pulso, PulsoMisto, NightRider, Laser }

impl KbEffect {
    pub const ALL: [KbEffect; 8] = [KbEffect::Fixo, KbEffect::Respiracao, KbEffect::Onda, KbEffect::OndaDupla,
        KbEffect::Pulso, KbEffect::PulsoMisto, KbEffect::NightRider, KbEffect::Laser];
    pub fn nome(self) -> &'static str {
        match self {
            KbEffect::Fixo => "Fixo", KbEffect::Respiracao => "Respiração", KbEffect::Onda => "Onda",
            KbEffect::OndaDupla => "Onda de duas cores", KbEffect::Pulso => "Pulso", KbEffect::PulsoMisto => "Pulso misto",
            KbEffect::NightRider => "Night rider", KbEffect::Laser => "Laser",
        }
    }
    fn code(self) -> u8 {
        match self {
            KbEffect::Fixo => 0x00, KbEffect::Respiracao => 0x02, KbEffect::Onda => 0x03, KbEffect::OndaDupla => 0x04,
            KbEffect::Pulso => 0x08, KbEffect::PulsoMisto => 0x09, KbEffect::NightRider => 0x0A, KbEffect::Laser => 0x0B,
        }
    }
    pub fn usa_duas_cores(self) -> bool { matches!(self, KbEffect::OndaDupla | KbEffect::PulsoMisto) }
}

/// Aplica um efeito animado no teclado: CC 80 <tipo> <tempo> 00 00 01 01 01 <ncores-1> R1 G1 B1 R2 G2 B2.
/// velocidade 1 (lento) a 10 (rapido).
pub fn keyboard_effect(d: &Dev, ef: KbEffect, velocidade: u8, c1: (u8, u8, u8), c2: (u8, u8, u8)) -> Result<(), String> {
    let mut r = cmd(0x80);
    r[2] = ef.code();
    r[3] = 11 - velocidade.clamp(1, 10);
    r[6] = 1; r[7] = 1; r[8] = 1;
    r[9] = if ef.usa_duas_cores() { 1 } else { 0 };
    r[10] = c1.0; r[11] = c1.1; r[12] = c1.2;
    r[13] = c2.0; r[14] = c2.1; r[15] = c2.2;
    set_feature(d, r)
}

/// Pinta o teclado inteiro de uma cor fixa (efeito fixo + tecla por tecla, alcanca F1, F12, microfone e mudo).
pub fn keyboard_solid(d: &Dev, (r, g, b): (u8, u8, u8)) -> Result<(), String> {
    static_effect(d, r, g, b)?;
    pause(100)?;
    color(d, r, g, b)?;
    key_colors(d, &(0..=150).collect::<Vec<u8>>(), r, g, b)
}

/// Brilho do teclado (global e por tecla), 0 a 100.
pub fn keyboard_brightness(d: &Dev, pct: u32) -> Result<(), String> {
    brightness(d, pct)?;
    pause(50)?;
    key_brightness(d, pct)
}

/// Efeitos da controladora central (acao 0x24 do alien-tools).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CentralEffect { Fixo, Respiracao, Morph, Pulso }

impl CentralEffect {
    pub const ALL: [CentralEffect; 4] = [CentralEffect::Fixo, CentralEffect::Respiracao, CentralEffect::Morph, CentralEffect::Pulso];
    pub fn nome(self) -> &'static str {
        match self { CentralEffect::Fixo => "Fixo", CentralEffect::Respiracao => "Respiração", CentralEffect::Morph => "Morph (duas cores)", CentralEffect::Pulso => "Pulso" }
    }
    pub fn usa_duas_cores(self) -> bool { self == CentralEffect::Morph }
}

/// LEDs da central sem o botao de ligar (1 a 19).
pub fn central_leds() -> Vec<u8> { (1..20).collect() }

/// Monta uma animacao na central: 21 04 remove, 21 01 nova, 23 serie, 24 acoes, 21 03 finaliza e toca.
/// Cada acao tem 8 bytes: tipo (0 luz, 1 pulso, 2 morph), tempo, modo, 0, ritmo, R, G, B.
pub fn central_effect(d: &Dev, ef: CentralEffect, velocidade: u8, c1: (u8, u8, u8), c2: (u8, u8, u8), leds: &[u8]) -> Result<(), String> {
    if ef == CentralEffect::Fixo {
        return central_fixed(d, c1.0, c1.1, c1.2, leds);
    }
    let ritmo = 0x80u8.saturating_sub(velocidade.clamp(1, 10) * 0x0C); // mais rapido = ritmo menor
    let bloco = |tipo: u8, modo: u8, (r, g, b): (u8, u8, u8)| [tipo, 0x07, modo, 0x00, ritmo, r, g, b];
    let acoes: Vec<[u8; 8]> = match ef {
        CentralEffect::Pulso => vec![bloco(1, 0xDC, c1)],
        CentralEffect::Respiracao => vec![bloco(2, 0xCF, c1), bloco(2, 0xCF, (0, 0, 0))],
        CentralEffect::Morph => vec![bloco(2, 0xCF, c1), bloco(2, 0xCF, c2)],
        CentralEffect::Fixo => unreachable!(),
    };
    let ctl = |t: u8| elc_pkt(&[0x00, 0x03, 0x21, 0x00, t, 0xFF, 0xFF]);
    elc(d, ctl(4))?;
    elc(d, ctl(1))?;
    for chunk in leds.chunks(28) {
        let mut s = elc_pkt(&[0x00, 0x03, 0x23, 0x01, 0x00, chunk.len() as u8]);
        s[6..6 + chunk.len()].copy_from_slice(chunk);
        elc(d, s)?;
        let mut a = elc_pkt(&[0x00, 0x03, 0x24]);
        for (i, bl) in acoes.iter().take(3).enumerate() {
            a[3 + i * 8..3 + i * 8 + 8].copy_from_slice(bl);
        }
        elc(d, a)?;
    }
    elc(d, ctl(3)).map(|_| ())
}

/// Brilho da central, 0 a 100 (o firmware trabalha com "escurecimento", que e o inverso).
pub fn central_brightness(d: &Dev, pct: u8) -> Result<(), String> { central_dim(d, 100 - pct.min(100)) }

/// Cor do botao de ligar nos tres estados na tomada (dormindo, carregada, carregando).
pub fn power_button_color(d: &Dev, (r, g, b): (u8, u8, u8)) -> Result<(), String> {
    for id in [91u8, 92, 93] { power_anim(d, id, r, g, b, &[0])?; }
    Ok(())
}

/// A central puxa para o azul: metade do azul iguala o tom do teclado (FF00FF -> FF0080).
pub fn calibrar_central((r, g, b): (u8, u8, u8)) -> (u8, u8, u8) { (r, g, b / 2) }

/// Icone do programa (desenhado por codigo).
pub mod icone;
