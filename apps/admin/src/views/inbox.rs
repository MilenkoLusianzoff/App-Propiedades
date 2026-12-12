//! Bandeja: WhatsApp, correo y mensajes de la web en un solo lugar.

use api_types::admin::*;
use gpui::{AnyElement, Context, Focusable, FontWeight, SharedString, Window, div, prelude::*, px};

use super::status_colors;
use crate::app::{AdminApp, Load};
use crate::format;
use crate::theme::Theme;
use crate::ui;

const TABS: [&str; 4] = ["Todos", "WhatsApp", "Correo", "Web"];

/// Respuestas rápidas: (botón, texto que se carga en el campo).
const QUICK: [(&str, &str); 3] = [
    (
        "Confirmar visita",
        "¡Hola! El martes a las 17 h tenemos disponibilidad para visitar la propiedad. ¿Te queda bien?",
    ),
    (
        "Enviar link de pago",
        "Podés pagar desde tu cuenta en la web, en la sección Mis alquileres.",
    ),
    (
        "Pedir comprobante",
        "¿Nos podés mandar el comprobante de la transferencia así la conciliamos hoy?",
    ),
];

fn channel_tab(c: Channel) -> usize {
    match c {
        Channel::Whatsapp => 1,
        Channel::Email => 2,
        Channel::Web => 3,
    }
}

impl AdminApp {
    pub fn render_inbox(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let header = self
            .header(
                "Bandeja",
                "WhatsApp, correo y mensajes de la web en un solo lugar",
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
                    .child(self.conversation_list(cx))
                    .child(self.conversation_pane(cx))
                    .child(self.customer_pane(cx)),
            )
            .into_any_element()
    }

    fn conversation_list(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let mut tabs = div()
            .flex()
            .gap(px(4.))
            .p(px(10.))
            .border_b_1()
            .border_color(t.line);
        for (i, label) in TABS.iter().enumerate() {
            let on = self.inbox_tab == i;
            let hover = t.surface2;
            let mut tab = div()
                .id(("tab", i))
                .px(px(10.))
                .py(px(5.))
                .rounded(px(6.))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .child(*label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.inbox_tab = i;
                    cx.notify();
                }));
            tab = if on {
                tab.bg(t.accent_soft).text_color(t.accent)
            } else {
                tab.text_color(t.muted).hover(move |s| s.bg(hover))
            };
            tabs = tabs.child(tab);
        }

        let mut list = div()
            .id("conv-list")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(320.))
            .h_full()
            .overflow_y_scroll()
            .bg(t.surface)
            .border_r_1()
            .border_color(t.line)
            .child(tabs);

        let convs = match &self.conversations {
            Load::Ready(c) => c.clone(),
            Load::Failed(e) => {
                return list.child(div().p(px(12.)).child(ui::notice(&t, e.clone(), true)));
            }
            _ => {
                return list.child(div().p(px(16.)).child(ui::muted(&t, 13., "Cargando…")));
            }
        };
        let visible: Vec<_> = convs
            .iter()
            .filter(|c| self.inbox_tab == 0 || channel_tab(c.channel) == self.inbox_tab)
            .collect();
        if visible.is_empty() {
            list = list.child(
                div()
                    .p(px(16.))
                    .child(ui::muted(&t, 13., "No hay conversaciones.")),
            );
        }
        for c in visible {
            let id = c.conversation_id;
            let on = self.conversation_id == Some(id);
            let (ini, fg, bg) = match c.channel {
                Channel::Whatsapp => ("WA", t.accent, t.accent_soft),
                Channel::Email => ("@", t.warn, t.warn_soft),
                Channel::Web => ("W", t.ink, t.surface2),
            };
            let hover = t.surface2;
            let mut row = div()
                .id(SharedString::from(format!("conv-{id}")))
                .flex()
                .gap(px(12.))
                .items_start()
                .px(px(14.))
                .py(px(12.))
                .border_b_1()
                .border_color(t.line)
                .cursor_pointer()
                .child(
                    div()
                        .flex_none()
                        .size(px(34.))
                        .rounded_full()
                        .bg(bg)
                        .text_color(fg)
                        .border_1()
                        .border_color(t.line)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .font_weight(FontWeight::BOLD)
                        .child(ini),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(1.))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .font_weight(if c.awaiting_reply && !c.closed {
                                            FontWeight::BOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .truncate()
                                        .child(c.customer_name.clone()),
                                )
                                .child(ui::muted(&t, 12., format::short_when(c.last_at))),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(if c.closed { t.muted } else { t.ink })
                                .truncate()
                                .child(c.preview.clone()),
                        )
                        .child(ui::muted(
                            &t,
                            12.,
                            format!(
                                "{}, {}{}",
                                c.channel.label(),
                                c.topic.clone().unwrap_or_else(|| "consulta".into()),
                                if c.closed { ", resuelta" } else { "" }
                            ),
                        )),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.open_conversation(id, cx)));
            row = if on {
                row.bg(t.surface2).border_l_4().border_color(t.accent)
            } else {
                row.hover(move |s| s.bg(hover))
            };
            list = list.child(row);
        }
        list
    }

    fn conversation_pane(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let pane = div().flex().flex_col().flex_1().min_w_0().h_full().bg(t.bg);
        let conv = match &self.conversation {
            Load::Ready(c) => c.clone(),
            Load::Failed(e) => {
                return pane.child(div().p(px(24.)).child(ui::notice(&t, e.clone(), true)));
            }
            Load::Loading => {
                return pane.child(div().p(px(24.)).child(ui::notice(
                    &t,
                    "Cargando la conversación…",
                    false,
                )));
            }
            Load::Idle => {
                return pane.child(div().p(px(24.)).child(ui::notice(
                    &t,
                    "Elegí una conversación.",
                    false,
                )));
            }
        };
        let s = &conv.summary;
        let subtitle = match &conv.context.property_label {
            Some(p) => format!(
                "{}, {} {}",
                s.channel.label(),
                conv.context.relation.to_lowercase(),
                p
            ),
            None => s.channel.label().to_string(),
        };

        let top = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(24.))
            .py(px(14.))
            .bg(t.surface)
            .border_b_1()
            .border_color(t.line)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .child(s.customer_name.clone()),
                    )
                    .child(ui::muted(&t, 13., subtitle)),
            )
            .child(if s.closed {
                ui::badge("Resuelta", t.muted, t.surface2).into_any_element()
            } else {
                ui::button(&t, "resolver", "Marcar resuelta", false)
                    .on_click(cx.listener(|this, _, _, cx| this.close_conversation(cx)))
                    .into_any_element()
            });

        let mut thread = div()
            .id("thread")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(10.))
            .px(px(24.))
            .py(px(20.));
        let mut last_day = None;
        for m in &conv.messages {
            let day = format::ar(m.created_at).date();
            if last_day != Some(day) {
                last_day = Some(day);
                let label = if day == format::today() {
                    "Hoy".to_string()
                } else {
                    format::long_date(day)
                };
                thread = thread.child(
                    div()
                        .flex()
                        .justify_center()
                        .child(ui::muted(&t, 12., label)),
                );
            }
            let meta = format!(
                "{}{}",
                format::date_time(m.created_at)
                    .split(' ')
                    .next_back()
                    .unwrap_or_default(),
                m.author
                    .as_ref()
                    .map(|a| format!(", {}", a.split_whitespace().next().unwrap_or_default()))
                    .unwrap_or_default()
            );
            let bubble = if m.from_staff {
                div()
                    .self_end()
                    .bg(t.accent)
                    .text_color(t.surface)
                    .rounded_tl(px(12.))
                    .rounded_tr(px(12.))
                    .rounded_bl(px(12.))
                    .rounded_br(px(4.))
            } else {
                div()
                    .self_start()
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.line)
                    .rounded_tl(px(12.))
                    .rounded_tr(px(12.))
                    .rounded_br(px(12.))
                    .rounded_bl(px(4.))
            };
            thread = thread.child(
                bubble
                    .max_w(gpui::relative(0.7))
                    .px(px(14.))
                    .py(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(div().text_size(px(14.)).child(m.body.clone()))
                    .child(div().text_size(px(11.)).opacity(0.75).child(meta)),
            );
        }

        let mut quick = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(ui::muted(&t, 12., "Respuestas rápidas"));
        for (i, (label, text)) in QUICK.iter().enumerate() {
            let hover = t.surface2;
            quick = quick.child(
                div()
                    .id(("quick", i))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(px(14.))
                    .border_1()
                    .border_color(t.line)
                    .bg(t.surface)
                    .text_size(px(12.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(*label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.reply.update(cx, |input, cx| input.set_text(*text, cx));
                        let handle = this.reply.read(cx).focus_handle(cx);
                        window.focus(&handle, cx);
                    })),
            );
        }
        let can_send = !self.reply.read(cx).text().trim().is_empty() && !self.sending;
        let composer = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .px(px(24.))
            .py(px(14.))
            .bg(t.surface)
            .border_t_1()
            .border_color(t.line)
            .child(quick)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(div().flex_1().child(self.reply.clone()))
                    .child({
                        let b = ui::button(
                            &t,
                            "enviar",
                            if self.sending { "Enviando…" } else { "Enviar" },
                            true,
                        );
                        if can_send {
                            b.on_click(cx.listener(|this, _, _, cx| this.send_reply(cx)))
                        } else {
                            b.opacity(0.5).cursor_default()
                        }
                    }),
            )
            .child(ui::muted(
                &t,
                12.,
                format!(
                    "Se responde por {}. Por ahora queda guardado en la conversación; el envío por WhatsApp y Gmail se activa cuando se conecten esas cuentas.",
                    s.channel.label()
                ),
            ));

        pane.child(top).child(thread).child(composer)
    }

    fn customer_pane(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let fx = self.fx_rate();
        let mut pane = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(300.))
            .h_full()
            .gap(px(18.))
            .p(px(20.))
            .bg(t.surface)
            .border_l_1()
            .border_color(t.line);
        let Some(conv) = self.conversation.ready().cloned() else {
            return pane;
        };
        let ctx = &conv.context;
        pane = pane.child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(ui::muted(&t, 12., "Cliente"))
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::BOLD)
                        .child(conv.summary.customer_name.clone()),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .truncate()
                        .child(conv.customer_email.clone()),
                )
                .children(
                    conv.customer_phone
                        .clone()
                        .map(|p| div().text_size(px(13.)).child(p)),
                ),
        );

        let mut rel = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(14.))
            .rounded(px(10.))
            .bg(t.surface2)
            .child(ui::muted(&t, 12., ctx.relation.clone()))
            .children(ctx.property_label.clone().map(|p| {
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(p)
            }));
        if !ctx.last_months.is_empty() {
            let mut bars = div().flex().gap(px(4.));
            for m in &ctx.last_months {
                let color = match m.state {
                    MonthState::Paid => t.accent,
                    MonthState::PaidLate | MonthState::DueToday => t.warn,
                    MonthState::Overdue => t.danger,
                    MonthState::Pending | MonthState::None => t.line,
                };
                bars = bars.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(px(3.))
                        .child(div().h(px(8.)).rounded(px(2.)).bg(color))
                        .child(ui::muted(&t, 10., format::month_short(m.month))),
                );
            }
            rel = rel.child(bars);
        }
        if let Some(status) = ctx.status {
            let (fg, _) = status_colors(&t, status);
            let text = match (status, ctx.overdue_debt) {
                (LotStatus::Overdue, Some(d)) => format!("Debe {}", format::money(d)),
                (LotStatus::DueSoon, _) => "Cuota por vencer o a conciliar".into(),
                _ => status.label().to_string(),
            };
            rel = rel.child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(fg)
                            .child(text),
                    )
                    .children(
                        ctx.overdue_debt
                            .filter(|d| d.cents > 0)
                            .and_then(|d| format::converted(d, fx))
                            .map(|s| ui::muted(&t, 12., s)),
                    ),
            );
        }
        pane = pane.child(rel);

        let mut actions = div().flex().flex_col().gap(px(8.));
        if let Some(contract) = ctx.contract_id {
            actions = actions.child(
                ui::button(&t, "ver-pagos", "Ver historial de pagos", false)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_contract(contract, cx))),
            );
        }
        let property = conv.property_id.or_else(|| {
            ctx.contract_id.and_then(|c| {
                self.portfolio.ready().and_then(|lots| {
                    lots.iter()
                        .find(|l| l.contract.as_ref().is_some_and(|k| k.contract_id == c))
                        .map(|l| l.property_id)
                })
            })
        });
        if let Some(p) = property {
            actions = actions.child(
                ui::button(&t, "ubicar", "Ubicar en el mapa", false)
                    .on_click(cx.listener(move |this, _, _, cx| this.show_on_map(p, cx))),
            );
        }
        pane.child(actions).child(div().flex_1()).child(ui::muted(
            &t,
            12.,
            "Las respuestas salen desde el número de WhatsApp Business y la casilla de la inmobiliaria, no desde tu cuenta personal.",
        ))
    }
}
