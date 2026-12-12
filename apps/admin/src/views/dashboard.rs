//! Panel: cobranza del mes, cartera alquilada, pendientes del día y últimos pagos.

use api_types::admin::*;
use domain::{Currency, Money, fx::FxRate};
use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px, relative};

use super::status_colors;
use crate::app::{AdminApp, Load, LotLabel};
use crate::format;
use crate::theme::Theme;
use crate::ui;

impl AdminApp {
    pub fn render_dashboard(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = Theme::get(cx);
        let subtitle = format::long_date(format::today());
        let header = self.header("Panel", subtitle, None, cx).into_any_element();

        let body: AnyElement = match &self.dashboard {
            Load::Idle | Load::Loading => ui::notice(&t, "Cargando el panel…", false),
            Load::Failed(e) => ui::notice(&t, format!("No se pudo cargar el panel. {e}"), true),
            Load::Ready(d) => {
                let d = d.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(self.collections_card(&d, &t))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(20.))
                            .items_start()
                            .child(self.portfolio_card(cx))
                            .child(self.todo_card(&d, cx)),
                    )
                    .child(self.recent_payments_card(&d, cx))
                    .into_any_element()
            }
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(
                div()
                    .id("dashboard-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .px(px(32.))
                    .pt(px(24.))
                    .pb(px(32.))
                    .child(body),
            )
            .into_any_element()
    }

    fn collections_card(&self, d: &Dashboard, t: &Theme) -> impl IntoElement {
        let fx = self.fx_rate();
        let expected = format::total_ars(&d.expected, fx);
        let collected = format::total_ars(&d.collected, fx);
        let overdue_month = format::total_ars(&d.overdue_this_month, fx);
        let overdue_total = format::total_ars(&d.overdue_total, fx);
        let frac = |m: Money| {
            if expected.cents > 0 {
                (m.cents as f32 / expected.cents as f32).clamp(0., 1.)
            } else {
                0.
            }
        };
        let paid_f = frac(collected);
        let overdue_f = frac(overdue_month);
        let pending_f = (1. - paid_f - overdue_f).max(0.);
        let pct = |f: f32| format!("{}%", (f * 100.).round() as i32);
        let usd =
            |m: Money, fx: Option<FxRate>| fx.map(|fx| format::money(fx.convert(m, Currency::Usd)));

        let stat = |label: SharedString, value: SharedString, sub: Option<String>, danger: bool| {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(if danger { t.danger } else { t.muted })
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if danger { t.danger } else { t.ink })
                        .child(value),
                )
                .children(sub.map(|s| div().text_size(px(12.)).text_color(t.muted).child(s)))
        };

        let segment = |f: f32, color, first: bool, last: bool| {
            let mut s = div().h_full().w(relative(f)).bg(color).rounded(px(2.));
            if first {
                s = s.rounded_l(px(6.));
            }
            if last {
                s = s.rounded_r(px(6.));
            }
            s
        };
        let contracts = |n: i64| {
            if n == 1 {
                "1 contrato".to_string()
            } else {
                format!("{n} contratos")
            }
        };

        ui::card(t)
            .px(px(26.))
            .py(px(22.))
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_end()
                    .gap(px(24.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(ui::muted(
                                t,
                                14.,
                                format!("Cobranza de {}", format::month_name(d.month)),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(8.))
                                    .mt(px(4.))
                                    .child(
                                        div()
                                            .text_size(px(38.))
                                            .font_weight(FontWeight::BOLD)
                                            .child(format::money(collected)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(17.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.muted)
                                            .child(format!(
                                                "de {} esperados",
                                                format::money(expected)
                                            )),
                                    ),
                            )
                            .children(
                                usd(collected, fx)
                                    .zip(usd(expected, fx))
                                    .map(|(a, b)| ui::muted(t, 14., format!("{a} de {b}"))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(32.))
                            .child(stat(
                                "Cobrados".into(),
                                format!("{} de {}", d.contracts_paid, d.contracts_active).into(),
                                None,
                                false,
                            ))
                            .child(stat(
                                "Vencen esta semana".into(),
                                contracts(d.contracts_due_week).into(),
                                None,
                                false,
                            ))
                            .child(stat(
                                format!("En mora, {}", contracts(d.contracts_overdue)).into(),
                                format::money(overdue_total).into(),
                                usd(overdue_total, fx),
                                true,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .h(px(12.))
                    .gap(px(3.))
                    .child(segment(paid_f, t.accent, true, false))
                    .child(segment(pending_f, t.line, paid_f == 0., overdue_f == 0.))
                    .child(segment(overdue_f, t.danger, false, true)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(20.))
                    .child(
                        ui::legend(t.accent, t.accent, "", false, t)
                            .child(format!("Cobrado {}", pct(paid_f))),
                    )
                    .child(
                        ui::legend(t.line, t.line, "", false, t)
                            .child(format!("Pendiente, aún en plazo {}", pct(pending_f))),
                    )
                    .child(
                        ui::legend(t.danger, t.danger, "", false, t)
                            .child(format!("Vencido sin pagar {}", pct(overdue_f))),
                    ),
            )
    }

    /// Grilla de la cartera alquilada: un lote por propiedad.
    pub fn portfolio_card(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let label_idx = match self.lot_label {
            LotLabel::Street => 0,
            LotLabel::Contract => 1,
            LotLabel::Lot => 2,
        };
        let entity = cx.entity().downgrade();
        let picker = ui::segmented(
            &t,
            "lot-label",
            &["Calle", "Contrato", "Lote"],
            label_idx,
            move |i, _, cx| {
                entity
                    .update(cx, |this, cx| {
                        this.lot_label = [LotLabel::Street, LotLabel::Contract, LotLabel::Lot][i];
                        cx.notify();
                    })
                    .ok();
            },
        );

        let mut card = ui::card(&t)
            .flex_grow(1.)
            .flex_basis(px(560.))
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap(px(12.))
                    .child(ui::h2("Cartera alquilada"))
                    .child(picker)
                    .child(
                        div()
                            .flex()
                            .gap(px(14.))
                            .child(ui::legend(t.accent_soft, t.accent, "Al día", false, &t))
                            .child(ui::legend(t.warn_soft, t.warn, "Vence pronto", false, &t))
                            .child(ui::legend(t.danger_soft, t.danger, "En mora", false, &t))
                            .child(ui::legend(t.surface, t.muted, "Disponible", true, &t)),
                    ),
            );

        let lots = match &self.portfolio {
            Load::Ready(lots) => lots.clone(),
            Load::Failed(e) => {
                return card.child(ui::notice(
                    &t,
                    format!("No se pudo cargar la cartera. {e}"),
                    true,
                ));
            }
            _ => return card.child(ui::notice(&t, "Cargando la cartera…", false)),
        };

        let mut grid = div().grid().grid_cols(12).gap(px(6.));
        for lot in &lots {
            let (fg, bg) = status_colors(&t, lot.status);
            let (l1, l2) = lot_lines(lot, self.lot_label);
            let id = lot.property_id;
            let selected = self.selected_lot == Some(id);
            let mut tile = div()
                .id(SharedString::from(format!("lot-{id}")))
                .flex()
                .flex_col()
                .justify_center()
                .items_center()
                .min_h(px(46.))
                .px(px(2.))
                .py(px(4.))
                .rounded(px(6.))
                .border_1()
                .border_color(fg)
                .bg(if lot.status == LotStatus::Available {
                    t.surface
                } else {
                    bg
                })
                .text_color(fg)
                .text_size(px(11.))
                .font_weight(FontWeight::BOLD)
                .overflow_hidden()
                .cursor_pointer()
                .child(div().whitespace_nowrap().child(l1))
                .child(
                    div()
                        .whitespace_nowrap()
                        .font_weight(FontWeight::MEDIUM)
                        .child(l2),
                )
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered && this.selected_lot != Some(id) {
                        this.selected_lot = Some(id);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.open_lot(id, cx)));
            if lot.status == LotStatus::Available {
                tile = tile.border_dashed();
            }
            if selected {
                tile = tile.border_2().border_color(t.ink);
            }
            grid = grid.child(tile);
        }
        card = card.child(grid);

        if let Some(lot) = self
            .selected_lot
            .and_then(|id| lots.iter().find(|l| l.property_id == id))
        {
            card = card.child(lot_strip(lot, fx, &t, cx));
        }
        card
    }

    fn todo_card(&self, d: &Dashboard, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let mut card = ui::card(&t)
            .flex_grow(1.)
            .flex_basis(px(320.))
            .min_w_0()
            .gap(px(4.))
            .child(ui::h2("Para resolver hoy").mb(px(8.)));
        if d.todo.is_empty() {
            card = card.child(ui::muted(&t, 14., "Nada pendiente. Buen día."));
        }
        let n = d.todo.len();
        for (i, item) in d.todo.iter().enumerate() {
            let (color, action) = match item.kind {
                TodoKind::Overdue => (t.danger, "Ver ficha"),
                TodoKind::AwaitingReply => (t.accent, "Responder"),
                TodoKind::Reconcile => (t.warn, "Conciliar"),
                TodoKind::ContractEnding => (t.warn, "Ver contrato"),
            };
            let detail = match item.amount {
                Some(m) => match format::converted(m, fx) {
                    Some(c) => format!("{}, {} ({c})", item.detail, format::money(m)),
                    None => format!("{}, {}", item.detail, format::money(m)),
                },
                None => item.detail.clone(),
            };
            let target = item.target;
            let mut row = div()
                .flex()
                .gap(px(12.))
                .py(px(10.))
                .child(ui::dot(color, 8.).mt(px(6.)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(item.title.clone()),
                        )
                        .child(ui::muted(&t, 13., detail)),
                )
                .child(
                    div()
                        .id(("todo", i))
                        .self_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.accent)
                        .cursor_pointer()
                        .whitespace_nowrap()
                        .hover(|s| s.underline())
                        .child(action)
                        .on_click(cx.listener(move |this, _, _, cx| match target {
                            TodoTarget::Contract(id) => this.open_contract(id, cx),
                            TodoTarget::Conversation(id) => this.open_conversation(id, cx),
                        })),
                );
            if i + 1 < n {
                row = row.border_b_1().border_color(t.line);
            }
            card = card.child(row);
        }
        card
    }

    fn recent_payments_card(&self, d: &Dashboard, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let cols: [(&str, f32, bool); 6] = [
            ("Fecha", 0.12, false),
            ("Inquilino", 0.20, false),
            ("Propiedad", 0.26, false),
            ("Medio", 0.16, false),
            ("Monto", 0.12, true),
            ("Estado", 0.14, false),
        ];
        let head = div()
            .flex()
            .border_b_1()
            .border_color(t.line)
            .children(cols.iter().map(|(name, w, right)| {
                let c = div()
                    .w(relative(*w))
                    .px(px(12.))
                    .py(px(10.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.muted)
                    .child(*name);
                if *right { c.flex().justify_end() } else { c }
            }));
        let n = d.recent_payments.len();
        let rows = d.recent_payments.iter().enumerate().map(|(i, p)| {
            let (fg, bg) = match p.status {
                PaymentStatus::Credited => (t.accent, t.accent_soft),
                PaymentStatus::ToReconcile => (t.warn, t.warn_soft),
                PaymentStatus::Rejected => (t.danger, t.danger_soft),
            };
            let contract = p.contract_id;
            let cell = |w: f32| div().w(relative(w)).px(px(12.)).py(px(12.)).min_w_0();
            let mut row = div()
                .id(("pay", i))
                .flex()
                .items_center()
                .text_size(px(14.))
                .cursor_pointer()
                .hover({
                    let h = t.surface2;
                    move |s| s.bg(h)
                })
                .on_click(cx.listener(move |this, _, _, cx| this.open_contract(contract, cx)))
                .child(
                    cell(0.12)
                        .text_color(t.muted)
                        .child(format::date_time(p.paid_at)),
                )
                .child(cell(0.20).truncate().child(p.tenant_name.clone()))
                .child(cell(0.26).truncate().child(p.property_label.clone()))
                .child(cell(0.16).child(payment_method_label(&p.provider)))
                .child(cell(0.12).flex().justify_end().child(
                    ui::money_stack(&t, p.amount, fx, 14., FontWeight::SEMIBOLD, t.ink).items_end(),
                ))
                .child(cell(0.14).flex().child(ui::badge(p.status.label(), fg, bg)));
            if i + 1 < n {
                row = row.border_b_1().border_color(t.line);
            }
            row
        });
        ui::card(&t)
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_baseline()
                    .child(ui::h2("Últimos pagos"))
                    .child(
                        div()
                            .id("ver-historial")
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.accent)
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .child("Ver historial")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.go(crate::app::Section::Payments, cx)
                            })),
                    ),
            )
            .child(head)
            .children(rows)
    }
}

/// Dos renglones del lote según el rótulo elegido.
pub fn lot_lines(lot: &PortfolioLot, label: LotLabel) -> (String, String) {
    let street = lot.address.trim_start_matches("Av. ");
    let mut parts = street.split_whitespace();
    let name = parts.next().unwrap_or_default();
    let number = street.split_whitespace().last().unwrap_or_default();
    let short: String = if name.chars().count() > 5 {
        format!("{}.", name.chars().take(4).collect::<String>())
    } else {
        name.to_string()
    };
    let unit = lot.unit.clone().unwrap_or_default();
    let floor = unit
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    match label {
        LotLabel::Street => (short, format!("{number} {floor}").trim().to_string()),
        LotLabel::Contract => (
            lot.contract
                .as_ref()
                .map(|c| c.code.clone())
                .unwrap_or_else(|| "Libre".into()),
            unit,
        ),
        LotLabel::Lot => (lot.lot_code.clone().unwrap_or_else(|| "—".into()), short),
    }
}

/// Franja con el resumen del lote seleccionado.
fn lot_strip(
    lot: &PortfolioLot,
    fx: Option<FxRate>,
    t: &Theme,
    cx: &mut Context<AdminApp>,
) -> impl IntoElement {
    let id = lot.property_id;
    let (title_sub, last, debt): (String, AnyElement, AnyElement) = match &lot.contract {
        Some(c) => {
            let last = match (c.last_payment_at, c.last_payment) {
                (Some(at), Some(m)) => div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!(
                                "{}, {}",
                                format::day_month(format::ar(at).date()),
                                format::money(m)
                            )),
                    )
                    .children(format::converted(m, fx).map(|s| ui::muted(t, 12., s)))
                    .into_any_element(),
                _ => ui::muted(t, 14., "Sin pagos").into_any_element(),
            };
            let debt = if c.overdue_debt.cents > 0 {
                ui::money_stack(t, c.overdue_debt, fx, 14., FontWeight::SEMIBOLD, t.danger)
                    .into_any_element()
            } else if let Some(next) = c.next_due_on.filter(|_| lot.status == LotStatus::DueSoon) {
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.warn)
                    .child(if next == format::today() {
                        "Vence hoy".to_string()
                    } else {
                        format!("Vence el {}", format::day_month(next))
                    })
                    .into_any_element()
            } else {
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("$ 0")
                    .into_any_element()
            };
            (
                format!(
                    "{}, inquilino {}. Contrato {}, lote {}",
                    lot.neighborhood.clone().unwrap_or_default(),
                    c.tenant_name,
                    c.code,
                    lot.lot_code.clone().unwrap_or_default()
                ),
                last,
                debt,
            )
        }
        None => (
            format!(
                "{}, sin inquilino. Lote {}",
                lot.neighborhood.clone().unwrap_or_default(),
                lot.lot_code.clone().unwrap_or_default()
            ),
            ui::muted(t, 14., lot.publish_status.label()).into_any_element(),
            ui::muted(t, 14., "—").into_any_element(),
        ),
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(24.))
        .px(px(16.))
        .py(px(14.))
        .rounded(px(10.))
        .bg(t.surface2)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(200.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(lot.full_address()),
                )
                .child(ui::muted(t, 13., title_sub)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .child(ui::muted(t, 12., "Último pago"))
                .child(last),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .child(ui::muted(t, 12., "Deuda"))
                .child(debt),
        )
        .child(
            ui::button(t, "abrir-ficha", "Abrir ficha", false)
                .on_click(cx.listener(move |this, _, _, cx| this.open_lot(id, cx))),
        )
}
