//! Sitio web: editar lo que ven los clientes de cada propiedad y publicarlo.

use api_types::admin::*;
use domain::{Currency, Money, Operation, PropertyKind};
use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px};

use crate::app::{AdminApp, Load};
use crate::format;
use crate::theme::Theme;
use crate::ui;

const STATUSES: [PublishStatus; 4] = [
    PublishStatus::Draft,
    PublishStatus::Published,
    PublishStatus::Reserved,
    PublishStatus::Closed,
];

fn kind_label(k: PropertyKind) -> &'static str {
    match k {
        PropertyKind::House => "Casa",
        PropertyKind::Apartment => "Departamento",
        PropertyKind::Ph => "PH",
        PropertyKind::Land => "Terreno",
        PropertyKind::Commercial => "Local",
        PropertyKind::Office => "Oficina",
    }
}

/// "185.000" o "185000" → 18500000 centavos. Ignora decimales.
fn parse_units(text: &str) -> Option<i64> {
    let whole = text.split(',').next().unwrap_or_default();
    let digits: String = whole.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<i64>().ok()?.checked_mul(100)
}

fn parse_small(text: &str) -> Option<i64> {
    let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

impl AdminApp {
    /// Copia una propiedad a los campos del formulario.
    pub fn fill_editor(&mut self, e: &PropertyEdit, cx: &mut Context<Self>) {
        let units = e.price.cents / 100;
        let ed = &mut self.editor;
        ed.title.update(cx, |i, cx| i.set_text(e.title.clone(), cx));
        ed.price
            .update(cx, |i, cx| i.set_text(units.to_string(), cx));
        ed.rooms.update(cx, |i, cx| {
            i.set_text(e.rooms.map(|r| r.to_string()).unwrap_or_default(), cx)
        });
        ed.area.update(cx, |i, cx| {
            i.set_text(e.area_m2.map(|r| r.to_string()).unwrap_or_default(), cx)
        });
        ed.description
            .update(cx, |i, cx| i.set_text(e.description.clone(), cx));
        ed.operation = e.operation;
        ed.currency = e.price.currency;
        ed.status = e.status;
        ed.featured = e.featured;
    }

    /// Lo que hay en el formulario, si es válido.
    fn current_edit(&self, cx: &Context<Self>) -> Result<PropertyEdit, &'static str> {
        let base = self
            .editor
            .property
            .ready()
            .ok_or("La propiedad todavía no cargó")?;
        let ed = &self.editor;
        let title = ed.title.read(cx).text().trim().to_string();
        if title.is_empty() {
            return Err("El título no puede quedar vacío");
        }
        let cents = parse_units(ed.price.read(cx).text()).ok_or("Revisá el precio")?;
        let rooms = parse_small(ed.rooms.read(cx).text()).and_then(|r| i16::try_from(r).ok());
        let area = parse_small(ed.area.read(cx).text()).and_then(|a| i32::try_from(a).ok());
        Ok(PropertyEdit {
            title,
            description: ed.description.read(cx).text().trim().to_string(),
            operation: ed.operation,
            kind: base.edit.kind,
            status: ed.status,
            price: Money::new(cents, ed.currency),
            rooms,
            area_m2: area,
            featured: ed.featured,
        })
    }

    fn editor_dirty(&self, cx: &Context<Self>) -> bool {
        let Some(base) = self.editor.property.ready() else {
            return false;
        };
        match self.current_edit(cx) {
            Ok(e) => serde_json::to_value(&e).ok() != serde_json::to_value(&base.edit).ok(),
            Err(_) => true,
        }
    }

    fn save_property(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.editor.property_id else {
            return;
        };
        let edit = match self.current_edit(cx) {
            Ok(e) => e,
            Err(msg) => {
                self.notify_toast(msg, true, cx);
                return;
            }
        };
        self.editor.saving = true;
        cx.notify();
        self.run(
            cx,
            move |api| api.put::<_, PropertyDetail>(&format!("/properties/{id}"), &edit),
            move |this, r, cx| {
                this.editor.saving = false;
                match r {
                    Ok(p) => {
                        if this.editor.property_id == Some(id) {
                            this.fill_editor(&p.edit.clone(), cx);
                            this.editor.property = Load::Ready(p);
                        }
                        this.notify_toast("Cambios publicados en la web", false, cx);
                        this.load_portfolio(cx);
                    }
                    Err(e) => this.notify_toast(format!("No se pudo guardar: {e:#}"), true, cx),
                }
            },
        );
    }

    fn discard_changes(&mut self, cx: &mut Context<Self>) {
        if let Some(edit) = self.editor.property.ready().map(|p| p.edit.clone()) {
            self.fill_editor(&edit, cx);
            cx.notify();
        }
    }

    pub fn render_editor(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let header = self
            .header(
                "Sitio web",
                "Lo que ves acá es lo que ven los clientes al publicar",
                None,
                cx,
            )
            .into_any_element();
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.property_list(cx))
                    .child(self.property_form(cx))
                    .child(self.property_preview(cx)),
            )
            .into_any_element()
    }

    fn property_list(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let mut list = div()
            .id("prop-list")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(300.))
            .h_full()
            .overflow_y_scroll()
            .bg(t.surface)
            .border_r_1()
            .border_color(t.line)
            .child(
                div()
                    .px(px(14.))
                    .py(px(12.))
                    .border_b_1()
                    .border_color(t.line)
                    .child(ui::muted(
                        &t,
                        12.,
                        "Publicadas y borradores primero. Las alquiladas figuran como no publicadas.",
                    )),
            );
        let Some(lots) = self.portfolio.ready() else {
            return list.child(div().p(px(16.)).child(ui::muted(&t, 13., "Cargando…")));
        };
        let rank = |s: PublishStatus| match s {
            PublishStatus::Published => 0,
            PublishStatus::Draft => 1,
            PublishStatus::Reserved => 2,
            PublishStatus::Closed => 3,
        };
        let mut items: Vec<&PortfolioLot> = lots.iter().collect();
        items.sort_by(|a, b| {
            rank(a.publish_status)
                .cmp(&rank(b.publish_status))
                .then_with(|| a.address.cmp(&b.address))
                .then_with(|| a.unit.cmp(&b.unit))
        });
        for lot in items {
            let id = lot.property_id;
            let on = self.editor.property_id == Some(id);
            let (fg, bg) = match lot.publish_status {
                PublishStatus::Published => (t.accent, t.accent_soft),
                PublishStatus::Draft => (t.warn, t.warn_soft),
                PublishStatus::Reserved => (t.warn, t.warn_soft),
                PublishStatus::Closed => (t.muted, t.surface2),
            };
            let op = match lot.operation {
                Operation::Sale => "Venta",
                Operation::Rent => "Alquiler",
            };
            let hover = t.surface2;
            let mut row = div()
                .id(SharedString::from(format!("p-{id}")))
                .flex()
                .gap(px(10.))
                .items_center()
                .px(px(14.))
                .py(px(10.))
                .border_b_1()
                .border_color(t.line)
                .cursor_pointer()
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
                        .child(ui::muted(
                            &t,
                            12.,
                            format!("{op}, {}", format::money(lot.price)),
                        ))
                        .children(format::converted(lot.price, fx).map(|s| ui::muted(&t, 11., s))),
                )
                .child(ui::badge(lot.publish_status.label(), fg, bg))
                .on_click(cx.listener(move |this, _, _, cx| this.open_property(id, cx)));
            row = if on {
                row.bg(t.surface2).border_l_4().border_color(t.accent)
            } else {
                row.hover(move |s| s.bg(hover))
            };
            list = list.child(row);
        }
        list
    }

    fn property_form(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let pane = div()
            .id("prop-form")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll();
        let p = match &self.editor.property {
            Load::Ready(p) => p.clone(),
            Load::Failed(e) => {
                return pane.child(div().p(px(24.)).child(ui::notice(&t, e.clone(), true)));
            }
            Load::Loading => {
                return pane.child(div().p(px(24.)).child(ui::notice(
                    &t,
                    "Cargando la propiedad…",
                    false,
                )));
            }
            Load::Idle => {
                return pane.child(div().p(px(24.)).child(ui::notice(
                    &t,
                    "Elegí una propiedad.",
                    false,
                )));
            }
        };

        let field = |label: &'static str, child: AnyElement| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.muted)
                        .child(label),
                )
                .child(child)
        };
        let entity = cx.entity().downgrade();
        let ops = ui::segmented(
            &t,
            "op",
            &["Alquiler", "Venta"],
            usize::from(self.editor.operation == Operation::Sale),
            {
                let entity = entity.clone();
                move |i, _, cx| {
                    entity
                        .update(cx, |this, cx| {
                            this.editor.operation = if i == 1 {
                                Operation::Sale
                            } else {
                                Operation::Rent
                            };
                            cx.notify();
                        })
                        .ok();
                }
            },
        );
        let currency = ui::segmented(
            &t,
            "cur",
            &["ARS", "USD"],
            usize::from(self.editor.currency == Currency::Usd),
            {
                let entity = entity.clone();
                move |i, _, cx| {
                    entity
                        .update(cx, |this, cx| {
                            this.editor.currency =
                                if i == 1 { Currency::Usd } else { Currency::Ars };
                            cx.notify();
                        })
                        .ok();
                }
            },
        );
        let status_idx = STATUSES
            .iter()
            .position(|s| *s == self.editor.status)
            .unwrap_or(0);
        let status = ui::segmented(
            &t,
            "status",
            &["Borrador", "Publicada", "Reservada", "No publicada"],
            status_idx,
            move |i, _, cx| {
                entity
                    .update(cx, |this, cx| {
                        this.editor.status = STATUSES[i];
                        cx.notify();
                    })
                    .ok();
            },
        );

        let price_cents = parse_units(self.editor.price.read(cx).text());
        let equiv = price_cents
            .map(|c| Money::new(c, self.editor.currency))
            .and_then(|m| format::converted(m, fx))
            .map(|s| format!("Equivale a {s} al dólar MEP"))
            .unwrap_or_else(|| "Ingresá el precio sin puntos ni centavos".into());

        let featured = self.editor.featured;
        let check = div()
            .id("featured")
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .text_size(px(14.))
            .child(
                div()
                    .size(px(18.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if featured { t.accent } else { t.line })
                    .bg(if featured { t.accent } else { t.surface })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(t.surface)
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .child(if featured { "✓" } else { "" }),
            )
            .child("Mostrar en la portada como destacada")
            .on_click(cx.listener(|this, _, _, cx| {
                this.editor.featured = !this.editor.featured;
                cx.notify();
            }));

        let dirty = self.editor_dirty(cx);
        let saving = self.editor.saving;
        let bar_text = if saving {
            "Publicando…".to_string()
        } else if dirty {
            "Hay cambios sin publicar".to_string()
        } else {
            format!(
                "Sin cambios. Última edición {}",
                format::date_time(p.updated_at)
            )
        };
        let mut discard = ui::button(&t, "descartar", "Descartar", false);
        let mut publish = ui::button(&t, "publicar", "Publicar cambios", true);
        if dirty && !saving {
            discard = discard.on_click(cx.listener(|this, _, _, cx| this.discard_changes(cx)));
            publish = publish.on_click(cx.listener(|this, _, _, cx| this.save_property(cx)));
        } else {
            discard = discard.opacity(0.5).cursor_default();
            publish = publish.opacity(0.5).cursor_default();
        }

        pane.child(
            div()
                .flex()
                .flex_col()
                .gap(px(18.))
                .px(px(28.))
                .py(px(24.))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .items_baseline()
                        .gap(px(12.))
                        .child(ui::h2(match &p.unit {
                            Some(u) => format!("{}, {u}", p.address),
                            None => p.address.clone(),
                        }))
                        .child(ui::muted(
                            &t,
                            13.,
                            format!(
                                "{} · {}",
                                kind_label(p.edit.kind),
                                p.neighborhood.clone().unwrap_or_else(|| p.city.clone())
                            ),
                        )),
                )
                .child(field(
                    "Título del aviso",
                    self.editor.title.clone().into_any_element(),
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(16.))
                        .child(field(
                            "Operación",
                            div().flex().child(ops).into_any_element(),
                        ))
                        .child(field(
                            "Precio",
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(8.))
                                        .items_center()
                                        .child(currency)
                                        .child(div().flex_1().child(self.editor.price.clone())),
                                )
                                .child(ui::muted(&t, 12., equiv))
                                .into_any_element(),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(16.))
                        .child(field(
                            "Ambientes",
                            self.editor.rooms.clone().into_any_element(),
                        ))
                        .child(field(
                            "Superficie (m²)",
                            self.editor.area.clone().into_any_element(),
                        )),
                )
                .child(field(
                    "Descripción",
                    self.editor.description.clone().into_any_element(),
                ))
                .child(field(
                    "Estado en la web",
                    div().flex().child(status).into_any_element(),
                ))
                .child(field(
                    "Fotos",
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .p(px(14.))
                        .rounded(px(10.))
                        .border_1()
                        .border_dashed()
                        .border_color(t.line)
                        .child(ui::muted(
                            &t,
                            13.,
                            "La carga de fotos llega con el almacenamiento de imágenes (R2/S3).",
                        ))
                        .into_any_element(),
                ))
                .child(check),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(28.))
                .py(px(14.))
                .border_t_1()
                .border_color(t.line)
                .bg(t.surface)
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.))
                        .text_color(if dirty { t.warn } else { t.muted })
                        .child(bar_text),
                )
                .child(discard)
                .child(publish),
        )
    }

    fn property_preview(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let mut pane = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(320.))
            .h_full()
            .gap(px(12.))
            .p(px(20.))
            .bg(t.surface2)
            .border_l_1()
            .border_color(t.line)
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.muted)
                    .child("Así se ve en la web"),
            );
        let Some(p) = self.editor.property.ready().cloned() else {
            return pane;
        };
        let ed = &self.editor;
        let title = ed.title.read(cx).text().to_string();
        let price = parse_units(ed.price.read(cx).text()).map(|c| Money::new(c, ed.currency));
        let rooms = parse_small(ed.rooms.read(cx).text());
        let area = parse_small(ed.area.read(cx).text());
        let specs = [
            rooms.map(|r| format!("{r} amb.")),
            area.map(|a| format!("{a} m²")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
        let op = match ed.operation {
            Operation::Sale => "VENTA",
            Operation::Rent => "ALQUILER",
        };
        let card = div()
            .flex()
            .flex_col()
            .rounded(px(12.))
            .overflow_hidden()
            .bg(t.surface)
            .border_1()
            .border_color(t.line)
            .child(
                div()
                    .h(px(170.))
                    .bg(t.accent_soft)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(t.accent)
                    .text_size(px(13.))
                    .child("Foto de portada"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .p(px(16.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(t.accent)
                            .child(op),
                    )
                    .children(price.map(|m| {
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::BOLD)
                            .child(format::money(m))
                    }))
                    .children(
                        price
                            .and_then(|m| format::converted(m, fx))
                            .map(|s| ui::muted(&t, 12., s)),
                    )
                    .child(
                        div()
                            .mt(px(6.))
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(ui::muted(
                        &t,
                        13.,
                        format!(
                            "{}, {}",
                            p.address,
                            p.neighborhood.clone().unwrap_or_else(|| p.city.clone())
                        ),
                    ))
                    .child(ui::muted(&t, 13., specs)),
            );
        pane = pane.child(card);
        if ed.status != PublishStatus::Published {
            pane = pane.child(ui::notice(
                &t,
                format!(
                    "Con estado \"{}\" la propiedad no aparece en la web.",
                    ed.status.label()
                ),
                false,
            ));
        }
        pane.child(ui::muted(
            &t,
            12.,
            "La vista previa usa el estilo de la web de clientes, que se diseña aparte.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_prices() {
        assert_eq!(parse_units("185.000"), Some(18_500_000));
        assert_eq!(parse_units("430000"), Some(43_000_000));
        assert_eq!(parse_units("1.200,50"), Some(120_000));
        assert_eq!(parse_units(""), None);
    }
}
