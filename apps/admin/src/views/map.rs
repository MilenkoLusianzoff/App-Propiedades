//! Mapa de la cartera con tiles de OpenStreetMap.
//!
//! Cada propiedad es un pin del color de su estado. Pasar el mouse muestra el
//! último pago, la deuda y el inquilino; hacer click abre la ficha. El mapa se
//! arrastra con el mouse y se acerca con la rueda o los botones.
//!
//! Los tiles se descargan en segundo plano y se guardan en una carpeta de caché
//! del sistema, como pide la política de uso de OpenStreetMap. Para producción
//! conviene un proveedor de tiles propio o pago (`ADMIN_TILE_URL`).

use std::collections::HashMap;
use std::f64::consts::PI;
use std::path::PathBuf;

use api_types::LatLng;
use api_types::admin::*;
use domain::Operation;
use gpui::{
    AnyElement, Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point,
    ScrollEvent, SharedString, Window, div, img, prelude::*, px,
};
use uuid::Uuid;

use super::status_colors;
use crate::app::{AdminApp, Load};
use crate::format;
use crate::theme::Theme;
use crate::ui::{self, icon};

const TILE: f64 = 256.;
const MIN_ZOOM: u8 = 11;
const MAX_ZOOM: u8 = 19;
/// Ancho de la lista a la izquierda del mapa.
const LIST_W: f32 = 320.;
const SIDEBAR_W: f32 = 232.;
const HEADER_H: f32 = 73.;

const FILTERS: [&str; 5] = ["Todas", "Al día", "Vence pronto", "En mora", "Disponibles"];

fn filter_matches(filter: usize, s: LotStatus) -> bool {
    match filter {
        1 => s == LotStatus::Current,
        2 => s == LotStatus::DueSoon,
        3 => s == LotStatus::Overdue,
        4 => s == LotStatus::Available,
        _ => true,
    }
}

enum Tile {
    Loading,
    Ready(PathBuf),
    Failed,
}

pub struct MapState {
    pub center: LatLng,
    pub zoom: u8,
    pub hovered: Option<Uuid>,
    pub filter: usize,
    fitted: bool,
    /// Posición del mouse y centro (en píxeles de mundo) al empezar a arrastrar.
    drag: Option<(Point<Pixels>, (f64, f64))>,
    scroll_acc: f32,
    tiles: HashMap<(u8, u32, u32), Tile>,
    tile_errors: usize,
}

impl Default for MapState {
    fn default() -> Self {
        Self {
            center: LatLng {
                lat: -34.5890,
                lng: -58.4290,
            },
            zoom: 16,
            hovered: None,
            filter: 0,
            fitted: false,
            drag: None,
            scroll_acc: 0.,
            tiles: HashMap::new(),
            tile_errors: 0,
        }
    }
}

/// Proyección Web Mercator: grados → píxeles de mundo al zoom dado.
pub fn project(p: LatLng, zoom: u8) -> (f64, f64) {
    let size = TILE * f64::from(1u32 << zoom);
    let x = (p.lng + 180.) / 360. * size;
    let lat = p.lat.to_radians();
    let y = (1. - (lat.tan() + 1. / lat.cos()).ln() / PI) / 2. * size;
    (x, y)
}

/// Inversa de `project`.
pub fn unproject(x: f64, y: f64, zoom: u8) -> LatLng {
    let size = TILE * f64::from(1u32 << zoom);
    let lng = x / size * 360. - 180.;
    let n = PI - 2. * PI * y / size;
    let lat = n.sinh().atan().to_degrees();
    LatLng { lat, lng }
}

impl MapState {
    /// Centra el mapa en la cartera la primera vez que llega.
    pub fn fit(&mut self, lots: &[PortfolioLot]) {
        if self.fitted || lots.is_empty() {
            return;
        }
        let n = lots.len() as f64;
        self.center = LatLng {
            lat: lots.iter().map(|l| l.location.lat).sum::<f64>() / n,
            lng: lots.iter().map(|l| l.location.lng).sum::<f64>() / n,
        };
        self.fitted = true;
    }

    pub fn center_on(&mut self, p: LatLng, zoom: u8) {
        self.center = p;
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.fitted = true;
    }

    fn zoom_by(&mut self, delta: i8) {
        let z = (self.zoom as i8 + delta).clamp(MIN_ZOOM as i8, MAX_ZOOM as i8) as u8;
        self.zoom = z;
    }
}

fn tile_url(z: u8, x: u32, y: u32) -> String {
    let template = std::env::var("ADMIN_TILE_URL")
        .unwrap_or_else(|_| "https://tile.openstreetmap.org/{z}/{x}/{y}.png".into());
    template
        .replace("{z}", &z.to_string())
        .replace("{x}", &x.to_string())
        .replace("{y}", &y.to_string())
}

fn tile_path(z: u8, x: u32, y: u32) -> PathBuf {
    std::env::temp_dir()
        .join("app-propiedades-tiles")
        .join(z.to_string())
        .join(x.to_string())
        .join(format!("{y}.png"))
}

impl AdminApp {
    fn ensure_tile(&mut self, key: (u8, u32, u32), cx: &mut Context<Self>) {
        if self.map.tiles.contains_key(&key) {
            return;
        }
        let (z, x, y) = key;
        let path = tile_path(z, x, y);
        if path.exists() {
            self.map.tiles.insert(key, Tile::Ready(path));
            return;
        }
        self.map.tiles.insert(key, Tile::Loading);
        let url = tile_url(z, x, y);
        self.run(
            cx,
            move |api| {
                let bytes = api.download(&url)?;
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::write(&path, bytes)?;
                Ok(path)
            },
            move |this, r, _| match r {
                Ok(path) => {
                    this.map.tiles.insert(key, Tile::Ready(path));
                }
                Err(e) => {
                    if this.map.tile_errors == 0 {
                        log::warn!("no se pudo bajar el tile {key:?}: {e:#}");
                    }
                    this.map.tile_errors += 1;
                    this.map.tiles.insert(key, Tile::Failed);
                }
            },
        );
    }

    pub fn render_map(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = Theme::get(cx);
        let lots: Vec<PortfolioLot> = self.portfolio.ready().cloned().unwrap_or_default();
        let subtitle = if lots.is_empty() {
            "Propiedades de la cartera".to_string()
        } else {
            let mut barrios: Vec<&str> = lots
                .iter()
                .filter_map(|l| l.neighborhood.as_deref())
                .collect();
            barrios.sort();
            barrios.dedup();
            format!("{} propiedades en {} barrios", lots.len(), barrios.len())
        };

        let mut chips = div().flex().flex_wrap().gap(px(6.));
        for (i, label) in FILTERS.iter().enumerate() {
            let count = lots.iter().filter(|l| filter_matches(i, l.status)).count();
            let on = self.map.filter == i;
            let hover = t.surface2;
            let mut chip = div()
                .id(("chip", i))
                .px(px(12.))
                .py(px(6.))
                .rounded(px(16.))
                .border_1()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .whitespace_nowrap()
                .child(format!("{label} {count}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.map.filter = i;
                    cx.notify();
                }));
            chip = if on {
                chip.bg(t.accent)
                    .border_color(t.accent)
                    .text_color(t.surface)
            } else {
                chip.bg(t.surface)
                    .border_color(t.line)
                    .text_color(t.ink)
                    .hover(move |s| s.bg(hover))
            };
            chips = chips.child(chip);
        }

        let header = self
            .header("Mapa", subtitle, Some(chips.into_any_element()), cx)
            .into_any_element();

        let body: AnyElement = match &self.portfolio {
            Load::Failed(e) => div()
                .p(px(24.))
                .child(ui::notice(
                    &t,
                    format!("No se pudo cargar la cartera. {e}"),
                    true,
                ))
                .into_any_element(),
            Load::Idle | Load::Loading => div()
                .p(px(24.))
                .child(ui::notice(&t, "Cargando la cartera…", false))
                .into_any_element(),
            Load::Ready(_) => div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(self.map_list(&lots, cx))
                .child(self.map_pane(&lots, window, cx))
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(body)
            .into_any_element()
    }

    fn map_list(&mut self, lots: &[PortfolioLot], cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let mut visible: Vec<&PortfolioLot> = lots
            .iter()
            .filter(|l| filter_matches(self.map.filter, l.status))
            .collect();
        visible.sort_by_key(|l| {
            std::cmp::Reverse(
                l.contract
                    .as_ref()
                    .map(|c| c.overdue_debt.cents)
                    .unwrap_or(-1),
            )
        });
        let mut list = div()
            .id("map-list")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(LIST_W))
            .h_full()
            .overflow_y_scroll()
            .bg(t.surface)
            .border_r_1()
            .border_color(t.line)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .px(px(14.))
                    .py(px(10.))
                    .border_b_1()
                    .border_color(t.line)
                    .text_size(px(12.))
                    .text_color(t.muted)
                    .child(format!("{} en la lista", visible.len()))
                    .child("Ordenadas por deuda"),
            );
        for lot in visible {
            let id = lot.property_id;
            let (fg, bg) = status_colors(&t, lot.status);
            let hovered = self.map.hovered == Some(id);
            let (badge, badge2) = match &lot.contract {
                Some(c) if c.overdue_debt.cents > 0 => (
                    format::money(c.overdue_debt),
                    format::converted(c.overdue_debt, fx),
                ),
                Some(_) => (lot.status.label().to_string(), None),
                None => (lot.publish_status.label().to_string(), None),
            };
            let sub = match &lot.contract {
                Some(c) => format!("{} · {}", c.tenant_name, c.code),
                None => match lot.operation {
                    Operation::Sale => format!("En venta, {}", format::money(lot.price)),
                    Operation::Rent => format!("Para alquilar, {}", format::money(lot.price)),
                },
            };
            let hover_bg = t.surface2;
            let mut row = div()
                .id(SharedString::from(format!("ml-{id}")))
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(14.))
                .py(px(10.))
                .border_b_1()
                .border_color(t.line)
                .cursor_pointer()
                .child(ui::dot(fg, 10.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(lot.full_address()),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(t.muted)
                                .truncate()
                                .child(sub),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .child(ui::badge(badge, fg, bg))
                        .children(badge2.map(|s| ui::muted(&t, 11., s))),
                )
                .on_hover(cx.listener(move |this, h: &bool, _, cx| {
                    if *h {
                        this.map.hovered = Some(id);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.open_lot(id, cx)));
            row = if hovered {
                row.bg(t.surface2)
            } else {
                row.hover(move |s| s.bg(hover_bg))
            };
            list = list.child(row);
        }
        list
    }

    fn map_pane(
        &mut self,
        lots: &[PortfolioLot],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let vp = window.viewport_size();
        let w = (f32::from(vp.width) - SIDEBAR_W - LIST_W).max(200.) as f64;
        let h = (f32::from(vp.height) - HEADER_H).max(200.) as f64;
        let z = self.map.zoom;
        let (cx0, cy0) = project(self.map.center, z);
        let ox = cx0 - w / 2.;
        let oy = cy0 - h / 2.;

        let mut pane = div()
            .id("map-pane")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(if t.dark {
                gpui::rgb(0x1B2533)
            } else {
                gpui::rgb(0xE5E9EE)
            })
            .cursor_grab()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let (x, y) = project(this.map.center, this.map.zoom);
                    this.map.drag = Some((e.position, (x, y)));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if let Some((start, (sx, sy))) = this.map.drag {
                    if e.pressed_button != Some(MouseButton::Left) {
                        this.map.drag = None;
                        return;
                    }
                    let dx = f64::from(f32::from(e.position.x - start.x));
                    let dy = f64::from(f32::from(e.position.y - start.y));
                    this.map.center = unproject(sx - dx, sy - dy, this.map.zoom);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.map.drag = None;
                    cx.notify();
                }),
            )
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                let dy = f32::from(e.delta.pixel_delta(px(20.)).y);
                this.map.scroll_acc += dy;
                if this.map.scroll_acc > 60. {
                    this.map.zoom_by(1);
                    this.map.scroll_acc = 0.;
                    cx.notify();
                } else if this.map.scroll_acc < -60. {
                    this.map.zoom_by(-1);
                    this.map.scroll_acc = 0.;
                    cx.notify();
                }
            }));

        // Tiles visibles.
        let max = (1u32 << z) as i64;
        let tx0 = (ox / TILE).floor() as i64;
        let ty0 = (oy / TILE).floor() as i64;
        let tx1 = ((ox + w) / TILE).floor() as i64;
        let ty1 = ((oy + h) / TILE).floor() as i64;
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                if ty < 0 || ty >= max {
                    continue;
                }
                let wx = tx.rem_euclid(max) as u32;
                let key = (z, wx, ty as u32);
                self.ensure_tile(key, cx);
                let left = px((tx as f64 * TILE - ox) as f32);
                let top = px((ty as f64 * TILE - oy) as f32);
                let base = div().absolute().left(left).top(top).size(px(TILE as f32));
                let tile = match self.map.tiles.get(&key) {
                    Some(Tile::Ready(path)) => base
                        .child(img(path.clone()).size_full())
                        // Los tiles son claros: en modo noche se atenúan.
                        .when(t.dark, |d| d.opacity(0.72)),
                    _ => base.border_1().border_color(t.line.opacity(0.5)),
                };
                pane = pane.child(tile);
            }
        }

        // Pines. Los del mismo edificio se abren en ronda para que no se tapen.
        let visible: Vec<&PortfolioLot> = lots
            .iter()
            .filter(|l| filter_matches(self.map.filter, l.status))
            .collect();
        let mut by_building: HashMap<&str, Vec<Uuid>> = HashMap::new();
        for l in &visible {
            by_building
                .entry(l.address.as_str())
                .or_default()
                .push(l.property_id);
        }
        let mut hovered_lot = None;
        for lot in visible {
            let group = &by_building[lot.address.as_str()];
            let (mut x, mut y) = if group.len() > 1 {
                // Centro del edificio = promedio del grupo.
                let pts: Vec<(f64, f64)> = lots
                    .iter()
                    .filter(|l| group.contains(&l.property_id))
                    .map(|l| project(l.location, z))
                    .collect();
                let n = pts.len() as f64;
                (
                    pts.iter().map(|p| p.0).sum::<f64>() / n,
                    pts.iter().map(|p| p.1).sum::<f64>() / n,
                )
            } else {
                project(lot.location, z)
            };
            if group.len() > 1 {
                let k = group
                    .iter()
                    .position(|id| *id == lot.property_id)
                    .unwrap_or(0) as f64;
                let angle = 2. * PI * k / group.len() as f64 - PI / 2.;
                let radius = 7. + 2. * group.len() as f64;
                x += radius * angle.cos();
                y += radius * angle.sin();
            }
            let x = x - ox;
            let y = y - oy;
            if x < -20. || y < -20. || x > w + 20. || y > h + 20. {
                continue;
            }
            let id = lot.property_id;
            let hovered = self.map.hovered == Some(id);
            if hovered {
                hovered_lot = Some((lot.clone(), x, y));
            }
            let (fg, _) = status_colors(&t, lot.status);
            let size = if hovered { 22. } else { 16. };
            let mut pin = div()
                .id(SharedString::from(format!("pin-{id}")))
                .absolute()
                .left(px(x as f32 - size / 2.))
                .top(px(y as f32 - size / 2.))
                .size(px(size))
                .rounded_full()
                .border_2()
                .border_color(t.surface)
                .bg(fg)
                .cursor_pointer()
                .shadow_sm()
                .on_hover(cx.listener(move |this, h: &bool, _, cx| {
                    if *h && this.map.hovered != Some(id) {
                        this.map.hovered = Some(id);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.open_lot(id, cx)));
            if lot.status == LotStatus::Available {
                pin = pin.bg(t.surface).border_color(fg).border_dashed();
            }
            pane = pane.child(pin);
        }

        if let Some((lot, x, y)) = hovered_lot {
            pane = pane.child(hover_card(&lot, x, y, w, h, fx, &t));
        }

        // Controles, leyenda y atribución.
        let zoom_btn = |id: &'static str, name: &'static str| {
            let hover = t.surface2;
            div()
                .id(id)
                .size(px(36.))
                .flex()
                .items_center()
                .justify_center()
                .bg(t.surface)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(icon(name, 16., t.ink))
        };
        pane = pane
            .child(
                div()
                    .absolute()
                    .top(px(16.))
                    .right(px(16.))
                    .flex()
                    .flex_col()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(t.line)
                    .shadow_sm()
                    .child(
                        zoom_btn("zoom-in", "mas").on_click(cx.listener(|this, _, _, cx| {
                            this.map.zoom_by(1);
                            cx.notify();
                        })),
                    )
                    .child(div().h(px(1.)).bg(t.line))
                    .child(zoom_btn("zoom-out", "menos").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.map.zoom_by(-1);
                            cx.notify();
                        },
                    ))),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(16.))
                    .left(px(16.))
                    .flex()
                    .gap(px(12.))
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.line)
                    .child(ui::legend(
                        t.accent,
                        t.accent,
                        "Alquilada al día",
                        false,
                        &t,
                    ))
                    .child(ui::legend(t.warn, t.warn, "Vence pronto", false, &t))
                    .child(ui::legend(t.danger, t.danger, "En mora", false, &t))
                    .child(ui::legend(t.surface, t.muted, "Disponible", true, &t)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(0.))
                    .right(px(0.))
                    .px(px(6.))
                    .py(px(2.))
                    .bg(t.surface.opacity(0.85))
                    .text_size(px(11.))
                    .text_color(t.muted)
                    .child("© colaboradores de OpenStreetMap"),
            );
        let all_failed = self.map.tile_errors > 0
            && !self.map.tiles.values().any(|t| matches!(t, Tile::Ready(_)));
        if all_failed {
            pane = pane.child(
                div()
                    .absolute()
                    .top(px(16.))
                    .left(px(16.))
                    .max_w(px(360.))
                    .child(ui::notice(
                        &t,
                        "No se pudieron descargar los tiles del mapa. Revisá la conexión o ADMIN_TILE_URL; los pines siguen funcionando.",
                        true,
                    )),
            );
        }
        pane
    }
}

/// Tarjeta del pin bajo el mouse: último pago, deuda, inquilino.
fn hover_card(
    lot: &PortfolioLot,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    fx: Option<domain::fx::FxRate>,
    t: &Theme,
) -> impl IntoElement {
    const CW: f64 = 300.;
    const CH: f64 = 190.;
    let left = if x + 18. + CW < w {
        x + 18.
    } else {
        (x - 18. - CW).max(8.)
    };
    let top = (y - CH / 2.).clamp(8., (h - CH - 8.).max(8.));
    let (fg, bg) = status_colors(t, lot.status);
    let kind = format!(
        "{}{}",
        lot.title,
        lot.area_m2.map(|a| format!(", {a} m²")).unwrap_or_default()
    );
    let cell = |label: &'static str, value: String, sub: Option<String>, color| {
        div()
            .flex()
            .flex_col()
            .child(ui::muted(t, 11., label))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(value),
            )
            .children(sub.map(|s| ui::muted(t, 11., s)))
    };
    let grid = match &lot.contract {
        Some(c) => {
            let last = match (c.last_payment_at, c.last_payment) {
                (Some(at), Some(m)) => (
                    format!(
                        "{}, {}",
                        format::day_month(format::ar(at).date()),
                        format::money(m)
                    ),
                    format::converted(m, fx),
                ),
                _ => ("Sin pagos".into(), None),
            };
            let debt_color = if c.overdue_debt.cents > 0 {
                t.danger
            } else {
                t.ink
            };
            div()
                .grid()
                .grid_cols(2)
                .gap(px(10.))
                .child(cell("Último pago", last.0, last.1, t.ink))
                .child(cell(
                    "Deuda",
                    format::money(c.overdue_debt),
                    format::converted(c.overdue_debt, fx).filter(|_| c.overdue_debt.cents > 0),
                    debt_color,
                ))
                .child(cell("Inquilino", c.tenant_name.clone(), None, t.ink))
                .child(cell(
                    "Contrato vence",
                    c.ends_on.map(format::date).unwrap_or_else(|| "—".into()),
                    None,
                    t.ink,
                ))
        }
        None => div().grid().grid_cols(2).gap(px(10.)).child(cell(
            match lot.operation {
                Operation::Sale => "Precio de venta",
                Operation::Rent => "Alquiler publicado",
            },
            format::money(lot.price),
            format::converted(lot.price, fx),
            t.ink,
        )),
    };
    div()
        .absolute()
        .left(px(left as f32))
        .top(px(top as f32))
        .w(px(CW as f32))
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(14.))
        .rounded(px(10.))
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .shadow_lg()
        .child(
            div()
                .flex()
                .justify_between()
                .items_start()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::BOLD)
                                .child(lot.full_address()),
                        )
                        .child(ui::muted(t, 12., kind)),
                )
                .child(ui::badge(lot.status.label(), fg, bg)),
        )
        .child(grid)
        .child(ui::muted(t, 11., "Click en el pin para abrir la ficha"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_roundtrip() {
        let p = LatLng {
            lat: -34.5916,
            lng: -58.4262,
        };
        let (x, y) = project(p, 15);
        let back = unproject(x, y, 15);
        assert!((back.lat - p.lat).abs() < 1e-9);
        assert!((back.lng - p.lng).abs() < 1e-9);
    }

    #[test]
    fn projection_known_tile() {
        // Obelisco (aprox.): tile 15/11069/19744 según la fórmula de la wiki de OSM.
        let (x, y) = project(
            LatLng {
                lat: -34.6037,
                lng: -58.3816,
            },
            15,
        );
        assert_eq!(((x / TILE) as u32, (y / TILE) as u32), (11069, 19744));
    }
}
