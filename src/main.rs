//! alienkb - linha de comando. O protocolo fica em lib.rs.

use alienkb::*;

fn usage() -> ! {
    eprintln!("uso:
  alienkb apagar                 apaga teclado + logo, traseira, ventoinhas e botao
  alienkb acender [RRGGBB]       acende tudo no brilho maximo, todas as teclas e luz de tras fixa na cor (padrao FF00FF)
  alienkb status                 estado do teclado
  alienkb brilho <0-100>         brilho global do teclado
  alienkb brilhoteclas <0-100>   brilho de todas as teclas
  alienkb cor <RRGGBB>           cor do teclado (ex.: alienkb cor FF00FF)
  alienkb ligar [RRGGBB]         efeito de cor fixa + brilho 100 no teclado
  alienkb central status         estado do controlador central
  alienkb central dim <0-100>    escurece o controlador central (0 = brilho total, 100 = apagado)
  alienkb central cor <RRGGBB> [ids]   cor direta nos LEDs (padrao: LED 0 = botao de ligar)");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() { usage(); }
    if args[0] == "apagar" || args[0] == "acender" {
        let cor = args.get(1).and_then(|v| parse_hex(v)).unwrap_or((0xFF, 0x00, 0xFF));
        match tudo(args[0] == "acender", cor) { Ok(()) => println!("ok"), Err(e) => { eprintln!("erro: {e}"); std::process::exit(1) } }
        return;
    }
    if args[0] == "central" {
        let c = match open_central() { Ok(c) => c, Err(e) => { eprintln!("erro: {e}"); std::process::exit(1) } };
        println!("dispositivo: {}", c.path);
        let res = match args.get(1).map(|s| s.as_str()) {
            Some("status") => central_status(&c),
            // SetColor do AWCC: 00 03 27 R G B 00 <n> <ids...>. LED 0 = botao de ligar.
            Some("cor") => {
                let (r, g, b) = args.get(2).and_then(|v| parse_hex(v)).unwrap_or_else(|| usage());
                let ids: Vec<u8> = args[3..].iter().filter_map(|v| v.parse().ok()).collect();
                let ids = if ids.is_empty() { vec![0u8] } else { ids };
                let mut p = elc_pkt(&[0x00, 0x03, 0x27, r, g, b, 0x00, ids.len() as u8]);
                p[8..8 + ids.len()].copy_from_slice(&ids);
                elc(&c, p).map(|x| println!("ELC 27 -> {}", hex(&x[..12])))
            }
            // Grava animacao de estado de energia (91 AC Sleep, 92 AC Carregada, 93 AC Carregando,
            // 94 DC Sleep, 95 DC Uso, 96 DC Bateria fraca) com cor fixa nos LEDs dados (padrao: LED 0, botao).
            Some("energia") => {
                let id: u8 = args.get(2).and_then(|v| v.parse().ok()).filter(|v| (91..=96).contains(v)).unwrap_or_else(|| usage());
                let (r, g, b) = args.get(3).and_then(|v| parse_hex(v)).unwrap_or_else(|| usage());
                let ids: Vec<u8> = args[4..].iter().filter_map(|v| v.parse().ok()).collect();
                let ids = if ids.is_empty() { vec![0u8] } else { ids };
                power_anim(&c, id, r, g, b, &ids)
            }
            // Cor fixa sem animacao; padrao LEDs 1..19 (tudo menos o botao de ligar).
            Some("fixo") => {
                let (r, g, b) = args.get(2).and_then(|v| parse_hex(v)).unwrap_or_else(|| usage());
                let ids: Vec<u8> = args[3..].iter().filter_map(|v| v.parse().ok()).collect();
                let ids = if ids.is_empty() { (1..20).collect() } else { ids };
                central_fixed(&c, r, g, b, &ids)
            }
            Some("dim") => central_dim(&c, args.get(2).and_then(|v| v.parse::<u8>().ok()).filter(|v| *v <= 100).unwrap_or_else(|| usage())),
            _ => usage(),
        };
        match res { Ok(()) => println!("ok"), Err(e) => { eprintln!("erro: {e}"); std::process::exit(1) } }
        return;
    }
    let d = match open_keyboard() { Ok(d) => d, Err(e) => { eprintln!("erro: {e}"); std::process::exit(1) } };
    println!("dispositivo: {}", d.path);
    let res = match args[0].as_str() {
        "status" => status(&d),
        "brilho" => brightness(&d, args.get(1).and_then(|v| v.parse().ok()).unwrap_or_else(|| usage())),
        "cor" => { let (r, g, b) = args.get(1).and_then(|v| parse_hex(v)).unwrap_or_else(|| usage()); color(&d, r, g, b) }
        "ligar" => {
            let (r, g, b) = args.get(1).and_then(|v| parse_hex(v)).unwrap_or((0x00, 0xA0, 0xFF));
            static_effect(&d, r, g, b)
                .and_then(|_| pause(100))
                .and_then(|_| key_brightness(&d, 100))
                .and_then(|_| pause(50))
                .and_then(|_| color(&d, r, g, b))
                .and_then(|_| brightness(&d, 100))
        }
        "estatico" => { let (r, g, b) = args.get(1).and_then(|v| parse_hex(v)).unwrap_or_else(|| usage()); static_effect(&d, r, g, b) }
        "init" => set_feature(&d, cmd(0x76)),
        "ler9c" => {
            let mut r = cmd(0x9C); r[2] = 0x80;
            set_feature(&d, r).and_then(|_| pause(100)).and_then(|_| get_feature(&d)).map(|x| println!("CC 9C 80 -> {}", hex(&x)))
        }
        // Cor por tecla: alienkb tecla RRGGBB <indices...> (indice do AWCC: 0 = Esc, 1..12 = F1..F12)
        "tecla" => {
            let (r, g, b) = args.get(1).and_then(|v| parse_hex(v)).unwrap_or_else(|| usage());
            let ids: Vec<u8> = args[2..].iter().filter_map(|v| v.parse().ok()).collect();
            if ids.is_empty() { usage(); }
            key_colors(&d, &ids, r, g, b)
        }
        "brilhoteclas" => key_brightness(&d, args.get(1).and_then(|v| v.parse().ok()).unwrap_or_else(|| usage())),
        _ => usage(),
    };
    match res { Ok(()) => println!("ok"), Err(e) => { eprintln!("erro: {e}"); std::process::exit(1) } }
}
