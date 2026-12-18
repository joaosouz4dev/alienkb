//! Icone do alienkb desenhado por codigo (sem arquivos de imagem nem dependencias):
//! um quadrado escuro arredondado com teclas acesas em degrade magenta -> violeta -> ciano.
//! Usado pelo build.rs (gera o .ico embutido no .exe) e pela janela (icone da barra de titulo).

#![allow(dead_code)]

fn rrect(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> f32 {
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (hx, hy) = ((x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
    let dx = (px - cx).abs() - hx;
    let dy = (py - cy).abs() - hy;
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) - r
}

/// Teclas em coordenadas 0..1: tres fileiras, a de baixo com barra de espaco.
fn teclas() -> Vec<(f32, f32, f32, f32)> {
    let (x0, x1, y0) = (0.17, 0.83, 0.28);
    let (h, gap) = (0.125, 0.055);
    let w = (x1 - x0 - 3.0 * gap) / 4.0;
    let mut v = Vec::new();
    for row in 0..2 {
        let y = y0 + row as f32 * (h + gap);
        for i in 0..4 {
            let x = x0 + i as f32 * (w + gap);
            v.push((x, y, x + w, y + h));
        }
    }
    let y = y0 + 2.0 * (h + gap);
    v.push((x0, y, x0 + w, y + h));
    v.push((x0 + w + gap, y, x0 + 3.0 * w + 2.0 * gap, y + h));
    v.push((x1 - w, y, x1, y + h));
    v
}

fn degrade(t: f32) -> [f32; 3] {
    let paradas = [[1.0, 0.0, 1.0], [0.54, 0.17, 1.0], [0.0, 0.82, 1.0]];
    let t = t.clamp(0.0, 1.0) * 2.0;
    let i = (t.floor() as usize).min(1);
    let f = t - i as f32;
    let (a, b) = (paradas[i], paradas[i + 1]);
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
}

/// Pixels RGBA (sem pre-multiplicar) do icone em size x size.
pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let ks = teclas();
    let m = 0.03;
    let raio_fundo = 0.22;
    let raio_tecla = 0.032;
    let ss = 4; // supersampling 4x4
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut cob_fundo, mut cob_tecla, mut cob_borda) = (0.0f32, 0.0f32, 0.0f32);
            for sy in 0..ss {
                for sx in 0..ss {
                    let x = (px as f32 + (sx as f32 + 0.5) / ss as f32) / s;
                    let y = (py as f32 + (sy as f32 + 0.5) / ss as f32) / s;
                    let df = rrect(x, y, m, m, 1.0 - m, 1.0 - m, raio_fundo);
                    if df <= 0.0 { cob_fundo += 1.0; }
                    if df <= 0.0 && df > -1.2 / s.max(32.0) { cob_borda += 1.0; }
                    if ks.iter().any(|k| rrect(x, y, k.0, k.1, k.2, k.3, raio_tecla) <= 0.0) { cob_tecla += 1.0; }
                }
            }
            let n = (ss * ss) as f32;
            let (cob_fundo, cob_tecla, cob_borda) = (cob_fundo / n, cob_tecla / n, cob_borda / n);
            let x = (px as f32 + 0.5) / s;
            let y = (py as f32 + 0.5) / s;
            // fundo: degrade vertical escuro
            let g = 0.10 - 0.05 * y;
            let mut c = [g, g, g * 1.25];
            // brilho em volta das teclas
            let d = ks.iter().map(|k| rrect(x, y, k.0, k.1, k.2, k.3, raio_tecla)).fold(f32::MAX, f32::min).max(0.0);
            let cor = degrade((x - 0.17) / 0.66);
            let glow = (-d / 0.055).exp() * 0.55;
            for i in 0..3 { c[i] += cor[i] * glow; }
            // borda sutil
            for i in 0..3 { c[i] = c[i] * (1.0 - cob_borda * 0.5) + 0.22 * cob_borda * 0.5; }
            // teclas: cor do degrade, mais clara em cima
            let claro = 1.0 + 0.25 * (0.5 - y).max(0.0);
            let tecla = [(cor[0] * claro).min(1.0), (cor[1] * claro + 0.06).min(1.0), (cor[2] * claro).min(1.0)];
            for i in 0..3 { c[i] = c[i] * (1.0 - cob_tecla) + tecla[i] * cob_tecla; }
            let a = cob_fundo;
            out.extend_from_slice(&[
                (c[0].clamp(0.0, 1.0) * 255.0) as u8,
                (c[1].clamp(0.0, 1.0) * 255.0) as u8,
                (c[2].clamp(0.0, 1.0) * 255.0) as u8,
                (a * 255.0) as u8,
            ]);
        }
    }
    out
}

/// Arquivo .ico com imagens BMP de 32 bits nos tamanhos dados.
pub fn ico(tamanhos: &[u32]) -> Vec<u8> {
    let mut imagens = Vec::new();
    for &t in tamanhos {
        let px = rgba(t);
        let mascara_linha = ((t + 31) / 32 * 4) as usize;
        let mut b = Vec::new();
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&(t as i32).to_le_bytes());
        b.extend_from_slice(&((t * 2) as i32).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        b.extend_from_slice(&[0u8; 24]);
        for y in (0..t).rev() {
            for x in 0..t {
                let i = ((y * t + x) * 4) as usize;
                b.extend_from_slice(&[px[i + 2], px[i + 1], px[i], px[i + 3]]);
            }
        }
        b.extend(std::iter::repeat(0u8).take(mascara_linha * t as usize));
        imagens.push((t, b));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(imagens.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * imagens.len() as u32;
    for (t, b) in &imagens {
        let lado = if *t >= 256 { 0 } else { *t as u8 };
        out.extend_from_slice(&[lado, lado, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += b.len() as u32;
    }
    for (_, b) in imagens { out.extend(b); }
    out
}

fn crc32(dados: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in dados {
        c ^= b as u32;
        for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; }
    }
    !c
}

/// PNG sem compressao (blocos "stored" do deflate), para pre-visualizar o icone.
pub fn png(size: u32) -> Vec<u8> {
    let px = rgba(size);
    let mut cru = Vec::new();
    for y in 0..size as usize {
        cru.push(0u8);
        cru.extend_from_slice(&px[y * size as usize * 4..(y + 1) * size as usize * 4]);
    }
    let mut z = vec![0x78, 0x01];
    let blocos: Vec<&[u8]> = cru.chunks(65535).collect();
    for (i, bl) in blocos.iter().enumerate() {
        z.push(if i + 1 == blocos.len() { 1 } else { 0 });
        z.extend_from_slice(&(bl.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(bl.len() as u16)).to_le_bytes());
        z.extend_from_slice(bl);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &cru { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |tipo: &[u8], dados: &[u8]| {
        out.extend_from_slice(&(dados.len() as u32).to_be_bytes());
        let mut td = tipo.to_vec();
        td.extend_from_slice(dados);
        out.extend_from_slice(&td);
        out.extend_from_slice(&crc32(&td).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}
