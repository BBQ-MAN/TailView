//! 보기 처리 창(M11 A5): 색 조정·확대 필터·알파 처리·색 관리. 값은 코어 `ViewOptions`에 쓰고(`set_options`가 범위로 깎는다)
//! 그릴 때 셰이더가 적용한다. 파일·섬네일·복사·저장은 원본 그대로다(D-162). 단축키·메뉴 명령은 코어 명령이고, 창은 슬라이더처럼
//! 명령 한 번으로 나타낼 수 없는 값만 직접 쓴다.

use super::ViewerApp;
use eframe::egui;
use tailview_core::view::adjust::{ADJUST_RANGE, GAMMA_RANGE, SHARPEN_RANGE};
use tailview_core::{
    AlphaMode, Channel, ColorMode, Command, MsgKey, UpscaleFilter, ViewOptions, text,
};

impl ViewerApp {
    pub(super) fn adjust_window(&mut self, ctx: &egui::Context) {
        if !self.viewer.adjust_open() {
            return;
        }
        let lang = self.lang;
        let before = *self.viewer.options();
        let mut o: ViewOptions = before;
        let (mut open, mut reset) = (true, false);
        let mut pick_profile = false;
        let mut clear_profile = false;
        egui::Window::new(text(lang, MsgKey::AdjustTitle))
            .id(egui::Id::unique("tailview_adjust"))
            .open(&mut open)
            .resizable(false)
            .default_pos(egui::pos2(24.0, 48.0))
            .show(ctx, |ui| {
                ui.weak(text(lang, MsgKey::AdjustNote));
                let a = &mut o.adjust;
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut a.invert, text(lang, MsgKey::AdjInvert));
                    ui.checkbox(&mut a.grayscale, text(lang, MsgKey::AdjGrayscale));
                    ui.checkbox(&mut a.sepia, text(lang, MsgKey::AdjSepia));
                });
                let range = -ADJUST_RANGE..=ADJUST_RANGE;
                for (label, slot, r) in [
                    (MsgKey::AdjBrightness, &mut a.brightness, range.clone()),
                    (MsgKey::AdjContrast, &mut a.contrast, range.clone()),
                    (MsgKey::AdjSaturation, &mut a.saturation, range),
                    (
                        MsgKey::AdjGamma,
                        &mut a.gamma_step,
                        -GAMMA_RANGE..=GAMMA_RANGE,
                    ),
                ] {
                    ui.add(egui::Slider::new(slot, r).text(text(lang, label)));
                }
                ui.horizontal(|ui| {
                    ui.label(text(lang, MsgKey::AdjChannel));
                    for (c, key) in [
                        (Channel::All, MsgKey::AdjChannelAll),
                        (Channel::R, MsgKey::AdjChannelR),
                        (Channel::G, MsgKey::AdjChannelG),
                        (Channel::B, MsgKey::AdjChannelB),
                    ] {
                        ui.selectable_value(&mut a.channel, c, text(lang, key));
                    }
                });
                ui.separator();
                ui.label(text(lang, MsgKey::AdjUpscale));
                for (f, key) in [
                    (UpscaleFilter::Nearest, MsgKey::AdjUpscaleNearest),
                    (UpscaleFilter::Linear, MsgKey::AdjUpscaleLinear),
                    (UpscaleFilter::Sharp, MsgKey::AdjUpscaleSharp),
                ] {
                    ui.radio_value(&mut o.upscale, f, text(lang, key));
                }
                if o.upscale == UpscaleFilter::Sharp {
                    ui.add(
                        egui::Slider::new(&mut o.sharpen, SHARPEN_RANGE.0..=SHARPEN_RANGE.1)
                            .text(text(lang, MsgKey::AdjSharpen)),
                    );
                }
                ui.separator();
                ui.label(text(lang, MsgKey::AdjAlpha));
                for (m, key) in [
                    (AlphaMode::Background, MsgKey::AdjAlphaBackground),
                    (AlphaMode::Checker, MsgKey::AdjAlphaChecker),
                    (AlphaMode::Solid, MsgKey::AdjAlphaSolid),
                    (AlphaMode::Ignore, MsgKey::AdjAlphaIgnore),
                ] {
                    ui.radio_value(&mut o.alpha, m, text(lang, key));
                }
                if o.alpha == AlphaMode::Solid {
                    ui.horizontal(|ui| {
                        ui.label(text(lang, MsgKey::AdjSolidColor));
                        ui.color_edit_button_srgb(&mut o.alpha_solid);
                    });
                }
                ui.separator();
                ui.checkbox(&mut o.remember_adjust, text(lang, MsgKey::AdjRemember));
                reset = ui.button(text(lang, MsgKey::AdjReset)).clicked();
                ui.separator();
                ui.strong(text(lang, MsgKey::AdjColorTitle));
                ui.label(text(lang, MsgKey::AdjColorMode));
                for (m, key) in [
                    (ColorMode::Off, MsgKey::AdjColorOff),
                    (ColorMode::Srgb, MsgKey::AdjColorSrgb),
                    (ColorMode::Display, MsgKey::AdjColorDisplay),
                ] {
                    ui.radio_value(&mut o.color_mode, m, text(lang, key));
                }
                if o.color_mode == ColorMode::Display {
                    ui.label(text(lang, MsgKey::AdjDisplayProfile));
                    let shown = self
                        .settings
                        .display_profile
                        .as_ref()
                        .map(|p| p.display().to_string());
                    ui.horizontal(|ui| {
                        ui.label(shown.as_deref().unwrap_or("-"));
                        pick_profile = ui.button(text(lang, MsgKey::AdjDisplayChoose)).clicked();
                        clear_profile = shown.is_some()
                            && ui.button(text(lang, MsgKey::AdjDisplayClear)).clicked();
                    });
                    match self.display_profile_ok {
                        Some(true) => {
                            ui.label(text(lang, MsgKey::AdjDisplayOk));
                        }
                        Some(false) => {
                            ui.label(text(lang, MsgKey::AdjDisplayBad));
                        }
                        None => {}
                    }
                }
                ui.weak(text(lang, MsgKey::AdjColorRestart));
            });
        if o != before {
            self.viewer.set_options(o);
        }
        if reset {
            self.run(Command::AdjustReset);
        }
        if pick_profile {
            self.choose_display_profile();
        }
        if clear_profile {
            self.settings.display_profile = None;
            self.display_profile_ok = None;
            self.mark_dirty(std::time::Instant::now());
        }
        if !open {
            self.run(Command::AdjustWindowToggle);
        }
    }

    /// 파일 대화상자로 모니터 프로파일을 고르고 한 번 검증한다. 못 쓰는 파일이면 경로를 저장하되 안내가 뜬다
    /// (디코드는 프로파일 없음 = sRGB로 간다).
    fn choose_display_profile(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("ICC", &["icc", "icm"])
            .pick_file()
        else {
            return;
        };
        self.display_profile_ok = Some(tailview_core::color::load_display_profile(&path).is_some());
        self.settings.display_profile = Some(path);
        self.mark_dirty(std::time::Instant::now());
    }
}
