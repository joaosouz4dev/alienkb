//! alienkb-gui - janela para controlar a iluminacao do Alienware x17 R1.
//! Usa o mesmo protocolo da biblioteca (lib.rs) que a linha de comando.

#![windows_subsystem = "windows"]

use alienkb::*;
use eframe::egui;
use egui::{Align, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, RichText, Sense, Stroke, TextStyle, vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

type Rgb = [u8; 3];

#[derive(Clone)]
struct Config {
    kb_effect: KbEffect,
    kb_color: Rgb,
    kb_color2: Rgb,
    kb_speed: u8,
    brilho: u8,
    central_effect: CentralEffect,
    central_igual: bool,
    central_color: Rgb,
    central_color2: Rgb,
    central_speed: u8,
    calibrar: bool,
    botao_igual: bool,
    ligado: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            kb_effect: KbEffect::Fixo,
            kb_color: [0xFF, 0x00, 0xFF],
            kb_color2: [0x00, 0xA0, 0xFF],
            kb_speed: 5,
            brilho: 100,
            central_effect: CentralEffect::Fixo,
            central_igual: true,
            central_color: [0xFF, 0x00, 0xFF],
            central_color2: [0x00, 0xA0, 0xFF],
            central_speed: 5,
            calibrar: true,
            botao_igual: true,
            ligado: true,
        }
    }
}

fn rgb_hex(c: Rgb) -> String { format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }
fn hex_rgb(s: &str) -> Option<Rgb> { parse_hex(s).map(|(r, g, b)| [r, g, b]) }
fn t(c: Rgb) -> (u8, u8, u8) { (c[0], c[1], c[2]) }

fn config_path() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("alienkb").join("config.txt"))
}

impl Config {
    fn load() -> Config {
        let mut c = Config::default();
        let Some(p) = config_path() else { return c };
        let Ok(txt) = std::fs::read_to_string(p) else { return c };
        for line in txt.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "kb_effect" => if let Some(e) = KbEffect::ALL.iter().find(|e| e.nome() == v) { c.kb_effect = *e },
                "kb_color" => if let Some(x) = hex_rgb(v) { c.kb_color = x },
                "kb_color2" => if let Some(x) = hex_rgb(v) { c.kb_color2 = x },
                "kb_speed" => if let Ok(x) = v.parse() { c.kb_speed = x },
                "brilho" => if let Ok(x) = v.parse() { c.brilho = x },
                "central_effect" => if let Some(e) = CentralEffect::ALL.iter().find(|e| e.nome() == v) { c.central_effect = *e },
                "central_igual" => c.central_igual = v == "1",
                "central_color" => if let Some(x) = hex_rgb(v) { c.central_color = x },
                "central_color2" => if let Some(x) = hex_rgb(v) { c.central_color2 = x },
                "central_speed" => if let Ok(x) = v.parse() { c.central_speed = x },
                "calibrar" => c.calibrar = v == "1",
                "botao_igual" => c.botao_igual = v == "1",
                "ligado" => c.ligado = v != "0",
                _ => {}
            }
        }
        c
    }

    fn save(&self) {
        let Some(p) = config_path() else { return };
        if let Some(dir) = p.parent() { let _ = std::fs::create_dir_all(dir); }
        let b = |x: bool| if x { "1" } else { "0" };
        let txt = format!(
            "kb_effect={}\nkb_color={}\nkb_color2={}\nkb_speed={}\nbrilho={}\ncentral_effect={}\ncentral_igual={}\ncentral_color={}\ncentral_color2={}\ncentral_speed={}\ncalibrar={}\nbotao_igual={}\nligado={}\n",
            self.kb_effect.nome(), rgb_hex(self.kb_color), rgb_hex(self.kb_color2), self.kb_speed, self.brilho,
            self.central_effect.nome(), b(self.central_igual), rgb_hex(self.central_color), rgb_hex(self.central_color2),
            self.central_speed, b(self.calibrar), b(self.botao_igual), b(self.ligado),
        );
        let _ = std::fs::write(p, txt);
    }

    /// Cores que vao para a central (iguais ao teclado ou proprias, com calibracao de tom opcional).
    fn central_cores(&self) -> ((u8, u8, u8), (u8, u8, u8)) {
        let (c1, c2) = if self.central_igual { (self.kb_color, self.kb_color2) } else { (self.central_color, self.central_color2) };
        if self.calibrar { (calibrar_central(t(c1)), calibrar_central(t(c2))) } else { (t(c1), t(c2)) }
    }
}

/// Aplica tudo: teclado, central e botao de ligar.
fn aplicar(cfg: &Config) -> Result<(), String> {
    let k = open_keyboard()?;
    let c = open_central()?;
    if cfg.kb_effect == KbEffect::Fixo {
        keyboard_solid(&k, t(cfg.kb_color))?;
    } else {
        keyboard_effect(&k, cfg.kb_effect, cfg.kb_speed, t(cfg.kb_color), t(cfg.kb_color2))?;
    }
    keyboard_brightness(&k, cfg.brilho as u32)?;
    let (c1, c2) = cfg.central_cores();
    central_brightness(&c, cfg.brilho)?;
    central_effect(&c, cfg.central_effect, cfg.central_speed, c1, c2, &central_leds())?;
    if cfg.botao_igual {
        power_button_color(&c, c1)?;
    }
    Ok(())
}

// ---------- visual ----------

const BG: Color32 = Color32::from_rgb(0x0C, 0x0C, 0x10);
const CARD: Color32 = Color32::from_rgb(0x16, 0x16, 0x1C);
const BORDA: Color32 = Color32::from_rgb(0x26, 0x26, 0x2E);
const CONTROLE: Color32 = Color32::from_rgb(0x22, 0x22, 0x2A);
const CONTROLE_HOVER: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x36);
const TEXTO: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xF2);
const APAGADO: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x99);

/// Cores prontas (nome, cor do teclado).
const PRESETS: [(&str, Rgb); 10] = [
    ("Magenta", [0xFF, 0x00, 0xFF]),
    ("Roxo", [0x80, 0x00, 0xFF]),
    ("Azul", [0x00, 0x50, 0xFF]),
    ("Ciano", [0x00, 0xD0, 0xFF]),
    ("Verde", [0x00, 0xFF, 0x50]),
    ("Amarelo", [0xFF, 0xC8, 0x00]),
    ("Laranja", [0xFF, 0x50, 0x00]),
    ("Vermelho", [0xFF, 0x00, 0x20]),
    ("Rosa", [0xFF, 0x40, 0x90]),
    ("Branco", [0xFF, 0xFF, 0xFF]),
];

fn negrito() -> FontFamily { FontFamily::Name("negrito".into()) }

fn c32(c: Rgb) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }

/// Cor de destaque da interface: a cor do teclado, clareada se for escura demais para ler.
fn destaque(c: Rgb) -> Color32 {
    let lum = 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32;
    if lum < 70.0 {
        let k = |v: u8| (v as f32 * 0.6 + 255.0 * 0.4) as u8;
        Color32::from_rgb(k(c[0]), k(c[1]), k(c[2]))
    } else {
        c32(c)
    }
}

/// Texto escuro sobre cor clara, claro sobre escura.
fn texto_sobre(c: Color32) -> Color32 {
    let lum = 0.3 * c.r() as f32 + 0.59 * c.g() as f32 + 0.11 * c.b() as f32;
    if lum > 150.0 { Color32::from_rgb(0x10, 0x10, 0x14) } else { Color32::WHITE }
}

fn alfa(c: Color32, a: u8) -> Color32 { Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a) }

fn configurar_fontes(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    let mut tem = |nome: &str, arquivo: &str| -> bool {
        match std::fs::read(dir.join(arquivo)) {
            Ok(b) => { fonts.font_data.insert(nome.into(), Arc::new(egui::FontData::from_owned(b))); true }
            Err(_) => false,
        }
    };
    let normal = tem("segoe", "segoeui.ttf");
    let bold = tem("segoe-sb", "seguisb.ttf") || tem("segoe-sb", "segoeuib.ttf");
    let padrao = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if normal {
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe".into());
    }
    let mut neg = padrao;
    if bold { neg.insert(0, "segoe-sb".into()); } else if normal { neg.insert(0, "segoe".into()); }
    fonts.families.insert(negrito(), neg);
    ctx.set_fonts(fonts);
}

fn configurar_estilo(ctx: &egui::Context, acento: Color32) {
    ctx.global_style_mut(|s| {
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = Color32::from_rgb(0x10, 0x10, 0x15);
        v.faint_bg_color = CARD;
        v.override_text_color = Some(TEXTO);
        v.selection.bg_fill = acento;
        v.selection.stroke = Stroke::new(1.5, acento);
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(10);
        v.window_stroke = Stroke::new(1.0, BORDA);
        let r = CornerRadius::same(8);
        for (w, fill) in [
            (&mut v.widgets.noninteractive, CARD),
            (&mut v.widgets.inactive, CONTROLE),
            (&mut v.widgets.hovered, CONTROLE_HOVER),
            (&mut v.widgets.active, CONTROLE_HOVER),
            (&mut v.widgets.open, CONTROLE_HOVER),
        ] {
            w.corner_radius = r;
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, BORDA);
            w.fg_stroke = Stroke::new(1.0, TEXTO);
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDA);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, APAGADO);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, alfa(acento, 140));
        v.widgets.active.bg_stroke = Stroke::new(1.0, acento);
        s.visuals = v;
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.slider_width = 260.0;
        s.spacing.interact_size.y = 28.0;
        s.text_styles.insert(TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
        s.text_styles.insert(TextStyle::Heading, FontId::new(22.0, negrito()));
    });
}

fn card<R>(ui: &mut egui::Ui, titulo: &str, conteudo: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDA))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(titulo.to_uppercase()).family(negrito()).size(11.5).color(APAGADO));
            ui.add_space(4.0);
            conteudo(ui)
        })
        .inner
}

/// Botao em forma de "chip" (selecionavel).
fn chip(ui: &mut egui::Ui, selecionado: bool, texto: &str, acento: Color32) -> bool {
    let (fill, cor, borda) = if selecionado {
        (alfa(acento, 46), TEXTO, Stroke::new(1.5, acento))
    } else {
        (CONTROLE, APAGADO, Stroke::new(1.0, BORDA))
    };
    ui.add(
        egui::Button::new(RichText::new(texto).color(cor))
            .fill(fill)
            .stroke(borda)
            .corner_radius(CornerRadius::same(16))
            .min_size(vec2(0.0, 30.0)),
    )
    .clicked()
}

/// Interruptor estilo Windows 11.
fn interruptor(ui: &mut egui::Ui, ligado: &mut bool, texto: &str, acento: Color32) {
    ui.horizontal(|ui| {
        ui.label(texto);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
            if resp.clicked() { *ligado = !*ligado; }
            let t = ui.ctx().animate_bool(resp.id, *ligado);
            let fundo = if *ligado { acento } else { CONTROLE_HOVER };
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(11), fundo);
            let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
            let bola = if *ligado { texto_sobre(acento) } else { APAGADO };
            p.circle_filled(egui::pos2(x, rect.center().y), 7.0, bola);
            if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
        });
    });
}

/// Bolinha de cor clicavel.
fn amostra(ui: &mut egui::Ui, c: Rgb, selecionada: bool, dica: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let p = ui.painter();
    let centro = rect.center();
    if selecionada {
        p.circle_stroke(centro, 14.0, Stroke::new(2.0, TEXTO));
    } else if resp.hovered() {
        p.circle_stroke(centro, 14.0, Stroke::new(1.5, APAGADO));
    }
    p.circle_filled(centro, 10.5, c32(c));
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.on_hover_text(dica).clicked()
}

/// Botao redondo de liga/desliga, com brilho na cor de destaque quando ligado.
fn botao_energia(ui: &mut egui::Ui, ligado: bool, acento: Color32, habilitado: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(64.0, 64.0), if habilitado { Sense::click() } else { Sense::hover() });
    let t = ui.ctx().animate_bool(resp.id, ligado);
    let p = ui.painter();
    let c = rect.center();
    let cor = Color32::from_rgb(
        egui::lerp(0x55 as f32..=acento.r() as f32, t) as u8,
        egui::lerp(0x55 as f32..=acento.g() as f32, t) as u8,
        egui::lerp(0x60 as f32..=acento.b() as f32, t) as u8,
    );
    for (r, a) in [(31.0, 18.0), (28.0, 30.0), (25.5, 45.0)] {
        p.circle_filled(c, r, alfa(cor, (a * t) as u8));
    }
    let fundo = if resp.hovered() && habilitado { CONTROLE_HOVER } else { CONTROLE };
    p.circle_filled(c, 23.0, fundo);
    p.circle_stroke(c, 23.0, Stroke::new(2.0, alfa(cor, 120 + (100.0 * t) as u8)));
    // simbolo de energia: arco aberto em cima + traco vertical
    let r = 9.5;
    let pontos: Vec<egui::Pos2> = (0..=28)
        .map(|i| {
            let a = egui::lerp(-1.05_f32..=4.19, i as f32 / 28.0) - std::f32::consts::FRAC_PI_2;
            egui::pos2(c.x + r * a.cos(), c.y - r * a.sin())
        })
        .collect();
    let traco = Stroke::new(2.4, cor);
    p.add(egui::Shape::line(pontos, traco));
    p.line_segment([egui::pos2(c.x, c.y - 12.5), egui::pos2(c.x, c.y - 2.0)], traco);
    if habilitado && resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.on_hover_text(if ligado { "Apagar tudo" } else { "Acender tudo" }).clicked()
}

fn linha_cor(ui: &mut egui::Ui, rotulo: &str, c: &mut Rgb) {
    ui.horizontal(|ui| {
        ui.label(rotulo);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("#{}", rgb_hex(*c))).monospace().color(APAGADO));
            egui::color_picker::color_edit_button_srgb(ui, c);
        });
    });
}

fn velocidade(ui: &mut egui::Ui, v: &mut u8) {
    ui.horizontal(|ui| {
        ui.label("Velocidade");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().slider_width = 190.0;
            ui.add(egui::Slider::new(v, 1..=10).trailing_fill(true).show_value(true));
        });
    });
}

struct App {
    cfg: Config,
    ocupado: Arc<AtomicBool>,
    status: Arc<Mutex<String>>,
    acento: Color32,
}

impl App {
    fn rodar(&self, ctx: &egui::Context, nome: &'static str, tarefa: impl FnOnce() -> Result<(), String> + Send + 'static) {
        if self.ocupado.swap(true, Ordering::SeqCst) { return; }
        *self.status.lock().unwrap() = format!("{nome}...");
        let (ocupado, status, ctx) = (self.ocupado.clone(), self.status.clone(), ctx.clone());
        std::thread::spawn(move || {
            let msg = match tarefa() { Ok(()) => format!("{nome}: pronto"), Err(e) => format!("{nome}: erro - {e}") };
            *status.lock().unwrap() = msg;
            ocupado.store(false, Ordering::SeqCst);
            ctx.request_repaint();
        });
    }

    fn acender(&mut self, ctx: &egui::Context) {
        self.cfg.ligado = true;
        self.cfg.save();
        let cfg = self.cfg.clone();
        self.rodar(ctx, "Aplicado", move || aplicar(&cfg));
    }

    fn apagar(&mut self, ctx: &egui::Context) {
        self.cfg.ligado = false;
        self.cfg.save();
        self.rodar(ctx, "Apagado", move || tudo(false, (0, 0, 0)));
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let acento = destaque(self.cfg.kb_color);
        if acento != self.acento {
            self.acento = acento;
            configurar_estilo(&ctx, acento);
        }
        let ocupado = self.ocupado.load(Ordering::SeqCst);

        egui::Frame::new().fill(BG).inner_margin(Margin::same(18)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());

            // faixa de luz no topo, na cor atual
            let topo = ui.max_rect();
            let faixa = egui::Rect::from_min_size(topo.min - vec2(18.0, 18.0), vec2(topo.width() + 36.0, 3.0));
            ui.painter().rect_filled(faixa, CornerRadius::ZERO, if self.cfg.ligado { acento } else { BORDA });

            // cabecalho
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Iluminação").heading());
                    ui.label(RichText::new("Alienware x17 R1").color(APAGADO).size(13.0));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if botao_energia(ui, self.cfg.ligado, acento, !ocupado) {
                        if self.cfg.ligado { self.apagar(&ctx) } else { self.acender(&ctx) }
                    }
                    ui.label(RichText::new(if self.cfg.ligado { "LIGADO" } else { "DESLIGADO" })
                        .family(negrito()).size(11.5).color(if self.cfg.ligado { acento } else { APAGADO }));
                });
            });
            ui.add_space(10.0);

            egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - 62.0).show(ui, |ui| {
                card(ui, "Cor", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (nome, c) in PRESETS {
                            if amostra(ui, c, self.cfg.kb_color == c, nome) { self.cfg.kb_color = c; }
                        }
                    });
                    ui.add_space(2.0);
                    linha_cor(ui, "Personalizada", &mut self.cfg.kb_color);
                    ui.horizontal(|ui| {
                        ui.label("Brilho");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().slider_width = 190.0;
                            ui.add(egui::Slider::new(&mut self.cfg.brilho, 0..=100).suffix("%").trailing_fill(true));
                        });
                    });
                });
                ui.add_space(10.0);

                card(ui, "Teclado", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for e in KbEffect::ALL {
                            if chip(ui, self.cfg.kb_effect == e, e.nome(), acento) { self.cfg.kb_effect = e; }
                        }
                    });
                    if self.cfg.kb_effect.usa_duas_cores() { linha_cor(ui, "Segunda cor", &mut self.cfg.kb_color2); }
                    if self.cfg.kb_effect != KbEffect::Fixo { velocidade(ui, &mut self.cfg.kb_speed); }
                });
                ui.add_space(10.0);

                card(ui, "Tampa, traseira e ventoinhas", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for e in CentralEffect::ALL {
                            if chip(ui, self.cfg.central_effect == e, e.nome(), acento) { self.cfg.central_effect = e; }
                        }
                    });
                    interruptor(ui, &mut self.cfg.central_igual, "Mesma cor do teclado", acento);
                    if !self.cfg.central_igual {
                        linha_cor(ui, "Cor", &mut self.cfg.central_color);
                        if self.cfg.central_effect.usa_duas_cores() { linha_cor(ui, "Segunda cor", &mut self.cfg.central_color2); }
                    } else if self.cfg.central_effect.usa_duas_cores() {
                        linha_cor(ui, "Segunda cor", &mut self.cfg.kb_color2);
                    }
                    if self.cfg.central_effect != CentralEffect::Fixo { velocidade(ui, &mut self.cfg.central_speed); }
                    interruptor(ui, &mut self.cfg.calibrar, "Calibrar tom com o teclado", acento);
                    interruptor(ui, &mut self.cfg.botao_igual, "Botão de ligar na mesma cor", acento);
                });
            });

            // rodape: aplicar + status
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let texto = RichText::new("Aplicar").family(negrito()).size(15.0).color(texto_sobre(acento));
                let botao = egui::Button::new(texto).fill(acento).stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(10)).min_size(vec2(150.0, 40.0));
                if ui.add_enabled(!ocupado, botao).clicked() { self.acender(&ctx); }
                ui.add_space(6.0);
                if ocupado { ui.spinner(); }
                let st = self.status.lock().unwrap().clone();
                let cor = if st.contains("erro") { Color32::from_rgb(0xFF, 0x6B, 0x6B) } else { APAGADO };
                ui.label(RichText::new(st).color(cor).size(13.0));
            });
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) { self.cfg.save(); }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([480.0, 790.0])
            .with_min_inner_size([420.0, 520.0])
            .with_title("alienkb")
            .with_icon(Arc::new(egui::IconData { rgba: alienkb::icone::rgba(64), width: 64, height: 64 })),
        ..Default::default()
    };
    eframe::run_native(
        "alienkb",
        options,
        Box::new(|cc| {
            configurar_fontes(&cc.egui_ctx);
            Ok(Box::new(App {
                cfg: Config::load(),
                ocupado: Arc::new(AtomicBool::new(false)),
                status: Arc::new(Mutex::new(String::new())),
                acento: Color32::TRANSPARENT,
            }))
        }),
    )
}
