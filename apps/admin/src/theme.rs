//! Tema "Pizarra": azul acero, ocre para lo que vence y rojo para la mora,
//! con modo día y noche. Los colores salen del diseño elegido.

use gpui::{App, Global, Hsla, rgb};

pub const FONT: &str = "Manrope";

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    /// Fondo de la ventana.
    pub bg: Hsla,
    /// Superficie de tarjetas y barras.
    pub surface: Hsla,
    /// Superficie secundaria (filas seleccionadas, campos).
    pub surface2: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub warn: Hsla,
    pub warn_soft: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
}

impl Global for Theme {}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

impl Theme {
    pub fn day() -> Self {
        Self {
            dark: false,
            bg: c(0xEEF2F6),
            surface: c(0xFFFFFF),
            surface2: c(0xF4F7FA),
            line: c(0xD6DEE7),
            ink: c(0x14202E),
            muted: c(0x566476),
            accent: c(0x2F5D8A),
            accent_soft: c(0xE1EAF3),
            warn: c(0x9A5B00),
            warn_soft: c(0xF8EAD6),
            danger: c(0xB0322B),
            danger_soft: c(0xF6DEDC),
        }
    }

    pub fn night() -> Self {
        Self {
            dark: true,
            bg: c(0x0D1520),
            surface: c(0x131D2A),
            surface2: c(0x1A2636),
            line: c(0x243246),
            ink: c(0xE2E9F1),
            muted: c(0x95A3B5),
            accent: c(0x7FA9D6),
            accent_soft: c(0x1B2E45),
            warn: c(0xE9AE57),
            warn_soft: c(0x3B2C14),
            danger: c(0xF0807A),
            danger_soft: c(0x3F1F1E),
        }
    }

    pub fn get(cx: &App) -> Theme {
        *cx.global::<Theme>()
    }

    pub fn toggle(cx: &mut App) {
        let next = if Theme::get(cx).dark {
            Theme::day()
        } else {
            Theme::night()
        };
        cx.set_global(next);
        cx.refresh_windows();
    }
}

/// Cargar las tipografías incluidas en el binario.
pub fn load_fonts(cx: &App) {
    let fonts = vec![
        std::borrow::Cow::Borrowed(
            include_bytes!("../assets/fonts/Manrope-Regular.ttf").as_slice(),
        ),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/Manrope-Medium.ttf").as_slice()),
        std::borrow::Cow::Borrowed(
            include_bytes!("../assets/fonts/Manrope-SemiBold.ttf").as_slice(),
        ),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/fonts/Manrope-Bold.ttf").as_slice()),
    ];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        log::error!("no se pudo cargar Manrope: {err:#}");
    }
}
