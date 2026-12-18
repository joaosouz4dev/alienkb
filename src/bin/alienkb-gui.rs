//! alienkb-gui - janela para controlar a iluminacao do Alienware x17 R1.
//! Usa o mesmo protocolo da biblioteca (lib.rs) que a linha de comando.

#![windows_subsystem = "windows"]

use alienkb::*;
use eframe::egui;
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
            "kb_effect={}\nkb_color={}\nkb_color2={}\nkb_speed={}\nbrilho={}\ncentral_effect={}\ncentral_igual={}\ncentral_color={}\ncentral_color2={}\ncentral_speed={}\ncalibrar={}\nbotao_igual={}\n",
            self.kb_effect.nome(), rgb_hex(self.kb_color), rgb_hex(self.kb_color2), self.kb_speed, self.brilho,
            self.central_effect.nome(), b(self.central_igual), rgb_hex(self.central_color), rgb_hex(self.central_color2),
            self.central_speed, b(self.calibrar), b(self.botao_igual),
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

struct App {
    cfg: Config,
    ocupado: Arc<AtomicBool>,
    status: Arc<Mutex<String>>,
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
}

fn cor(ui: &mut egui::Ui, rotulo: &str, c: &mut Rgb) {
    ui.horizontal(|ui| {
        ui.label(rotulo);
        egui::color_picker::color_edit_button_srgb(ui, c);
        ui.monospace(format!("#{}", rgb_hex(*c)));
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Frame::central_panel(ui.style()).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let ocupado = self.ocupado.load(Ordering::SeqCst);
            ui.heading("Iluminação do Alienware x17 R1");
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let acender = ui.add_enabled(!ocupado, egui::Button::new("Acender").min_size(egui::vec2(140.0, 36.0)));
                let apagar = ui.add_enabled(!ocupado, egui::Button::new("Apagar").min_size(egui::vec2(140.0, 36.0)));
                if acender.clicked() {
                    self.cfg.save();
                    let cfg = self.cfg.clone();
                    self.rodar(&ctx, "Acender", move || aplicar(&cfg));
                }
                if apagar.clicked() {
                    self.rodar(&ctx, "Apagar", move || tudo(false, (0, 0, 0)));
                }
            });
            ui.add_space(4.0);
            ui.add(egui::Slider::new(&mut self.cfg.brilho, 0..=100).text("Brilho (%)"));
            ui.separator();

            ui.strong("Teclado");
            egui::ComboBox::from_id_salt("kb_effect")
                .selected_text(self.cfg.kb_effect.nome())
                .show_ui(ui, |ui| {
                    for e in KbEffect::ALL { ui.selectable_value(&mut self.cfg.kb_effect, e, e.nome()); }
                });
            cor(ui, "Cor", &mut self.cfg.kb_color);
            if self.cfg.kb_effect.usa_duas_cores() { cor(ui, "Segunda cor", &mut self.cfg.kb_color2); }
            if self.cfg.kb_effect != KbEffect::Fixo {
                ui.add(egui::Slider::new(&mut self.cfg.kb_speed, 1..=10).text("Velocidade"));
            }
            ui.separator();

            ui.strong("Tampa, traseira e ventoinhas");
            egui::ComboBox::from_id_salt("central_effect")
                .selected_text(self.cfg.central_effect.nome())
                .show_ui(ui, |ui| {
                    for e in CentralEffect::ALL { ui.selectable_value(&mut self.cfg.central_effect, e, e.nome()); }
                });
            ui.checkbox(&mut self.cfg.central_igual, "Mesma cor do teclado");
            if !self.cfg.central_igual {
                cor(ui, "Cor", &mut self.cfg.central_color);
                if self.cfg.central_effect.usa_duas_cores() { cor(ui, "Segunda cor", &mut self.cfg.central_color2); }
            } else if self.cfg.central_effect.usa_duas_cores() {
                ui.label("Morph usa a cor e a segunda cor do teclado.");
                cor(ui, "Segunda cor", &mut self.cfg.kb_color2);
            }
            if self.cfg.central_effect != CentralEffect::Fixo {
                ui.add(egui::Slider::new(&mut self.cfg.central_speed, 1..=10).text("Velocidade"));
            }
            ui.checkbox(&mut self.cfg.calibrar, "Calibrar tom (metade do azul, para igualar ao teclado)");
            ui.checkbox(&mut self.cfg.botao_igual, "Botão de ligar na mesma cor (na tomada)");
            ui.separator();

            ui.horizontal(|ui| {
                if ui.add_enabled(!ocupado, egui::Button::new("Aplicar")).clicked() {
                    self.cfg.save();
                    let cfg = self.cfg.clone();
                    self.rodar(&ctx, "Aplicar", move || aplicar(&cfg));
                }
                if ocupado { ui.spinner(); }
                ui.label(self.status.lock().unwrap().clone());
            });
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) { self.cfg.save(); }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([460.0, 520.0]).with_title("alienkb"),
        ..Default::default()
    };
    eframe::run_native(
        "alienkb",
        options,
        Box::new(|_cc| Ok(Box::new(App { cfg: Config::load(), ocupado: Arc::new(AtomicBool::new(false)), status: Arc::new(Mutex::new(String::new())) }))),
    )
}
