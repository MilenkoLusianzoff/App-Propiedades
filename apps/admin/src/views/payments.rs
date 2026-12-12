//! Pagos: ficha de cada contrato con los meses del año, los movimientos, la
//! deuda vencida, los próximos eventos y las notas internas.

use api_types::admin::*;
use domain::fx::FxRate;
use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px, relative};

use super::status_colors;
use crate::app::{AdminApp, Load};
use crate::format;
use crate::theme::Theme;
use crate::ui;

impl AdminApp {
    pub fn render_payments(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = Theme::get(cx);
        let (title, subtitle) = match self.contract.ready() {
            Some(c) => (
                match &c.unit {
                    Some(u) => format!("{}, {u}", c.address),
                    None => c.address.clone(),
                },
                format!(
                    "{} · Contrato {}",
                    c.neighborhood.clone().unwrap_or_default(),
                    c.code
                ),
            ),
            None => (
                "Pagos".into(),
                "Historial de pagos por propiedad e inquilino".into(),
            ),
        };
        let entity = cx.entity().downgrade();
        let view = ui::segmented(
            &t,
            "vista-pagos",
            &["Por propiedad", "Por inquilino"],
            usize::from(self.payments_by_tenant),
            move |i, _, cx| {
                entity
                    .update(cx, |this, cx| {
                        this.payments_by_tenant = i == 1;
                        cx.notify();
                    })
                    .ok();
            },
        );
        let header = self
            .header(title, subtitle, Some(view.into_any_element()), cx)
            .into_any_element();

        let detail: AnyElement = match &self.contract {
            Load::Idle => ui::notice(&t, "Elegí un contrato de la lista.", false),
            Load::Loading => ui::notice(&t, "Cargando la ficha…", false),
            Load::Failed(e) => ui::notice(&t, format!("No se pudo cargar la ficha. {e}"), true),
            Load::Ready(c) => {
                let c = c.clone();
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(20.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(20.))
                            .flex_grow(1.)
                            .flex_basis(px(520.))
                            .min_w_0()
                            .child(info_card(&c, self.fx_rate(), &t))
                            .child(months_card(&c, self.payments_by_tenant, &t))
                            .child(self.movements_card(&c, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(20.))
                            .flex_grow(1.)
                            .flex_basis(px(280.))
                            .min_w_0()
                            .child(self.debt_card(&c, cx))
                            .child(upcoming_card(&c, &t))
                            .child(self.notes_card(&c, cx)),
                    )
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
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.contract_list(cx))
                    .child(
                        div()
                            .id("payments-scroll")
                            .flex_1()
                            .min_w_0()
                            .overflow_y_scroll()
                            .px(px(32.))
                            .pt(px(24.))
                            .pb(px(32.))
                            .child(detail),
                    ),
            )
            .into_any_element()
    }

    /// Lista de contratos vigentes, los que deben primero.
    fn contract_list(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let filter = self.contract_filter.read(cx).text().to_lowercase();
        let mut list = div()
            .id("contract-list")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(272.))
            .h_full()
            .overflow_y_scroll()
            .bg(t.surface)
            .border_r_1()
            .border_color(t.line)
            .child(
                div()
                    .p(px(12.))
                    .border_b_1()
                    .border_color(t.line)
                    .child(self.contract_filter.clone()),
            );
        let Some(lots) = self.portfolio.ready() else {
            return list.child(
                div()
                    .p(px(16.))
                    .child(ui::muted(&t, 13., "Cargando contratos…")),
            );
        };
        let mut rented: Vec<&PortfolioLot> = lots
            .iter()
            .filter(|l| l.contract.is_some())
            .filter(|l| {
                filter.is_empty()
                    || l.full_address().to_lowercase().contains(&filter)
                    || l.contract.as_ref().is_some_and(|c| {
                        c.tenant_name.to_lowercase().contains(&filter)
                            || c.code.to_lowercase().contains(&filter)
                    })
            })
            .collect();
        let rank = |s: LotStatus| match s {
            LotStatus::Overdue => 0,
            LotStatus::DueSoon => 1,
            LotStatus::Current => 2,
            LotStatus::Available => 3,
        };
        rented.sort_by(|a, b| {
            rank(a.status)
                .cmp(&rank(b.status))
                .then_with(|| a.address.cmp(&b.address))
                .then_with(|| a.unit.cmp(&b.unit))
        });
        if rented.is_empty() {
            list = list.child(
                div()
                    .p(px(16.))
                    .child(ui::muted(&t, 13., "Sin resultados.")),
            );
        }
        for lot in rented {
            let c = lot.contract.as_ref().expect("filtrado arriba");
            let id = c.contract_id;
            let on = self.contract_id == Some(id);
            let (fg, _) = status_colors(&t, lot.status);
            let hover = t.surface2;
            let mut row = div()
                .id(SharedString::from(format!("c-{id}")))
                .flex()
                .gap(px(10.))
                .px(px(14.))
                .py(px(10.))
                .border_b_1()
                .border_color(t.line)
                .cursor_pointer()
                .child(ui::dot(fg, 8.).mt(px(6.)))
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
                            format!("{} · {}", c.tenant_name, c.code),
                        )),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.open_contract(id, cx)));
            row = if on {
                row.bg(t.surface2).border_l_4().border_color(t.accent)
            } else {
                row.hover(move |s| s.bg(hover))
            };
            list = list.child(row);
        }
        list
    }

    fn movements_card(&self, c: &ContractDetail, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let today = format::today();
        let cols: [(&str, f32); 6] = [
            ("Vence", 0.14),
            ("Concepto", 0.24),
            ("Medio", 0.18),
            ("Monto", 0.14),
            ("Estado", 0.16),
            ("Recibo", 0.14),
        ];
        let head = div()
            .flex()
            .border_b_1()
            .border_color(t.line)
            .children(cols.iter().map(|(name, w)| {
                div()
                    .w(relative(*w))
                    .px(px(10.))
                    .py(px(10.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.muted)
                    .child(*name)
            }));
        let n = c.movements.len();
        let rows = c.movements.iter().enumerate().map(|(i, m)| {
            let cell = |w: f32| div().w(relative(w)).px(px(10.)).py(px(11.)).min_w_0();
            let (label, fg, bg) = match m.state {
                ChargeState::Paid => ("Acreditado", t.accent, t.accent_soft),
                ChargeState::ToReconcile => ("A conciliar", t.warn, t.warn_soft),
                ChargeState::Overdue => ("Vencido", t.danger, t.danger_soft),
                ChargeState::Pending if m.due_on == today => ("Vence hoy", t.warn, t.warn_soft),
                ChargeState::Pending => ("Pendiente", t.muted, t.surface2),
            };
            let method = match (&m.provider, m.state) {
                (Some(p), _) => payment_method_label(p).to_string(),
                (None, ChargeState::ToReconcile) => "Transferencia".into(),
                _ => "Sin pagar".into(),
            };
            let receipt: AnyElement = match (m.state, m.pending_payment_id, &m.receipt_number) {
                (ChargeState::ToReconcile, Some(pid), _) => div()
                    .id(("conciliar", i))
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.accent)
                    .cursor_pointer()
                    .hover(|s| s.underline())
                    .child("Conciliar")
                    .on_click(cx.listener(move |this, _, _, cx| this.reconcile(pid, cx)))
                    .into_any_element(),
                (_, _, Some(r)) => div()
                    .text_color(t.accent)
                    .child(r.clone())
                    .into_any_element(),
                _ => ui::muted(&t, 13., "Pendiente").into_any_element(),
            };
            let mut row = div()
                .flex()
                .items_center()
                .text_size(px(14.))
                .child(cell(0.14).text_color(t.muted).child(format::date(m.due_on)))
                .child(cell(0.24).child(m.concept.clone()))
                .child(cell(0.18).child(method))
                .child(cell(0.14).child(ui::money_stack(
                    &t,
                    m.amount,
                    fx,
                    14.,
                    FontWeight::SEMIBOLD,
                    t.ink,
                )))
                .child(cell(0.16).flex().child(ui::badge(label, fg, bg)))
                .child(cell(0.14).child(receipt));
            if i + 1 < n {
                row = row.border_b_1().border_color(t.line);
            }
            row
        });
        ui::card(&t)
            .gap(px(8.))
            .child(ui::h2("Movimientos"))
            .child(head)
            .children(rows)
    }

    fn debt_card(&self, c: &ContractDetail, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let today = format::today();
        let overdue: Vec<&Movement> = c
            .movements
            .iter()
            .filter(|m| m.state == ChargeState::Overdue && m.due_on < today)
            .collect();
        let has_debt = c.overdue_debt.cents > 0;
        let property_id = c.property_id;
        let mut card = ui::card(&t)
            .border_color(if has_debt { t.danger } else { t.line })
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if has_debt { t.danger } else { t.muted })
                    .child("Deuda vencida"),
            )
            .child(ui::money_stack(
                &t,
                c.overdue_debt,
                fx,
                30.,
                FontWeight::BOLD,
                if has_debt { t.danger } else { t.ink },
            ));
        if !overdue.is_empty() {
            let mut list = div().flex().flex_col().gap(px(6.)).text_size(px(14.));
            for m in overdue.iter().rev() {
                let remaining =
                    domain::Money::new(m.amount.cents - m.paid.cents, m.amount.currency);
                list = list.child(
                    div()
                        .flex()
                        .justify_between()
                        .gap(px(8.))
                        .child(m.concept.clone())
                        .child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .child(format::money(remaining))
                                .children(
                                    format::converted(remaining, fx)
                                        .map(|s| div().text_color(t.muted).child(s)),
                                ),
                        ),
                );
            }
            card = card.child(list);
        }
        card.child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .child(
                    ui::button(&t, "ver-mapa", "Ver en el mapa", false).on_click(
                        cx.listener(move |this, _, _, cx| this.show_on_map(property_id, cx)),
                    ),
                )
                .child(
                    ui::button(&t, "ver-aviso", "Ver publicación", false).on_click(
                        cx.listener(move |this, _, _, cx| this.open_property(property_id, cx)),
                    ),
                ),
        )
    }

    fn notes_card(&self, c: &ContractDetail, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let mut card = ui::card(&t).child(ui::h2("Notas internas"));
        if c.notes.is_empty() {
            card = card.child(ui::muted(&t, 13., "Todavía no hay notas."));
        }
        for n in &c.notes {
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(14.)).child(n.body.clone()))
                    .child(ui::muted(
                        &t,
                        12.,
                        format!(
                            "{}, {}",
                            n.author.clone().unwrap_or_else(|| "Equipo".into()),
                            format::date_time(n.created_at)
                        ),
                    )),
            );
        }
        card.child(self.note.clone())
    }
}

fn info_card(c: &ContractDetail, fx: Option<FxRate>, t: &Theme) -> impl IntoElement {
    let item = |label: &'static str, value: AnyElement| {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(ui::muted(t, 12., label))
            .child(value)
    };
    let text = |s: String| {
        div()
            .text_size(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(s)
            .into_any_element()
    };
    let period = format!(
        "{} a {}",
        format::date(c.starts_on),
        c.ends_on
            .map(format::date)
            .unwrap_or_else(|| "sin fecha".into())
    );
    let adjustment = match (&c.adjustment_index, c.adjustment_months) {
        (Some(i), Some(3)) => format!("Trimestral por {i}"),
        (Some(i), Some(m)) => format!("Cada {m} meses por {i}"),
        (Some(i), None) => i.clone(),
        _ => "Sin ajuste".into(),
    };
    div()
        .grid()
        .grid_cols(4)
        .gap(px(18.))
        .p(px(22.))
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .rounded(px(12.))
        .child(item("Inquilino", text(c.tenant_name.clone())))
        .child(item(
            "Garantía",
            text(c.guarantee.clone().unwrap_or_else(|| "—".into())),
        ))
        .child(item("Contrato", text(period)))
        .child(item(
            "Propietario",
            text(c.owner_name.clone().unwrap_or_else(|| "—".into())),
        ))
        .child(item(
            "Alquiler actual",
            ui::money_stack(t, c.rent, fx, 15., FontWeight::SEMIBOLD, t.ink).into_any_element(),
        ))
        .child(item("Ajuste", text(adjustment)))
        .child(item(
            "Vence cada mes",
            text(
                c.due_day
                    .map(|d| format!("Día {d}"))
                    .unwrap_or_else(|| "—".into()),
            ),
        ))
        .child(item(
            "Expensas",
            text(if c.expenses_by_tenant {
                "Las paga el inquilino".into()
            } else {
                "Las paga el propietario".into()
            }),
        ))
        .child(item(
            "Contacto",
            div()
                .flex()
                .flex_col()
                .text_size(px(13.))
                .min_w_0()
                .child(div().truncate().child(c.tenant_email.clone()))
                .children(c.tenant_phone.clone())
                .into_any_element(),
        ))
}

fn months_card(c: &ContractDetail, by_tenant: bool, t: &Theme) -> impl IntoElement {
    let cells = if by_tenant {
        &c.tenant_months
    } else {
        &c.months
    };
    let first_name = c.tenant_name.split_whitespace().next().unwrap_or_default();
    let title = if by_tenant {
        format!("Pagos de {first_name} en todos sus contratos")
    } else {
        "Pagos de la propiedad".into()
    };
    let mut grid = div().grid().grid_cols(12).gap(px(6.));
    for m in cells {
        let (txt, fg, bg) = match m.state {
            MonthState::Paid => ("Pagó", t.accent, t.accent_soft),
            MonthState::PaidLate => ("Tarde", t.warn, t.warn_soft),
            MonthState::DueToday => ("Hoy", t.warn, t.warn_soft),
            MonthState::Overdue => ("Debe", t.danger, t.danger_soft),
            MonthState::Pending => ("Falta", t.muted, t.surface2),
            MonthState::None => ("", t.muted, t.surface),
        };
        let mut cell = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(8.))
            .py(px(10.))
            .rounded(px(6.))
            .bg(bg)
            .text_color(fg)
            .overflow_hidden()
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(format::month_short(m.month)),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .child(txt),
            );
        if m.state == MonthState::None {
            cell = cell.border_1().border_color(t.line).border_dashed();
        }
        grid = grid.child(cell);
    }
    ui::card(t)
        .child(
            div()
                .flex()
                .justify_between()
                .items_baseline()
                .child(ui::h2(title))
                .child(ui::muted(t, 13., c.year.to_string())),
        )
        .child(grid)
}

fn upcoming_card(c: &ContractDetail, t: &Theme) -> impl IntoElement {
    let mut card = ui::card(t).gap(px(10.)).child(ui::h2("Próximos eventos"));
    if c.upcoming.is_empty() {
        card = card.child(ui::muted(t, 13., "Nada programado."));
    }
    for e in &c.upcoming {
        card = card.child(
            div()
                .flex()
                .justify_between()
                .gap(px(8.))
                .text_size(px(14.))
                .child(e.label.clone())
                .child(div().text_color(t.muted).child(format::date(e.date))),
        );
    }
    card
}
