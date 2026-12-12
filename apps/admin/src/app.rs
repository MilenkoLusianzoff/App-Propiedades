//! Vista raíz: barra lateral, encabezado y la sección elegida.
//!
//! Todo el estado vive en `AdminApp`; cada sección se dibuja desde su módulo
//! en `views/`. Las llamadas a la API corren en el executor de fondo y, al
//! volver, actualizan el estado y redibujan.

use std::time::Duration;

use anyhow::Result;
use api_types::admin::*;
use domain::{Currency, Operation, fx::FxRate};
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px,
};
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::api::Api;
use crate::format;
use crate::input::{InputEvent, TextInput};
use crate::theme::{FONT, Theme};
use crate::ui::{self, icon};
use crate::views::map::MapState;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Dashboard,
    Map,
    Inbox,
    Payments,
    Web,
}

impl Section {
    pub const ALL: [Section; 5] = [
        Section::Dashboard,
        Section::Map,
        Section::Inbox,
        Section::Payments,
        Section::Web,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Dashboard => "Panel",
            Section::Map => "Mapa",
            Section::Inbox => "Bandeja",
            Section::Payments => "Pagos",
            Section::Web => "Sitio web",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Section::Dashboard => "panel",
            Section::Map => "mapa",
            Section::Inbox => "bandeja",
            Section::Payments => "pagos",
            Section::Web => "web",
        }
    }
}

/// Dato que llega de la API.
pub enum Load<T> {
    Idle,
    Loading,
    Ready(T),
    Failed(String),
}

impl<T> Load<T> {
    pub fn ready(&self) -> Option<&T> {
        match self {
            Load::Ready(v) => Some(v),
            _ => None,
        }
    }

    pub fn ready_mut(&mut self) -> Option<&mut T> {
        match self {
            Load::Ready(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_idle(&self) -> bool {
        matches!(self, Load::Idle)
    }

    fn from_result(r: Result<T>) -> Self {
        match r {
            Ok(v) => Load::Ready(v),
            Err(e) => Load::Failed(format!("{e:#}")),
        }
    }
}

/// Qué muestra cada lote de la grilla de cartera.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LotLabel {
    Street,
    Contract,
    Lot,
}

pub struct EditorState {
    pub property_id: Option<Uuid>,
    pub property: Load<PropertyDetail>,
    pub title: Entity<TextInput>,
    pub price: Entity<TextInput>,
    pub rooms: Entity<TextInput>,
    pub area: Entity<TextInput>,
    pub description: Entity<TextInput>,
    pub operation: Operation,
    pub currency: Currency,
    pub status: PublishStatus,
    pub featured: bool,
    pub saving: bool,
}

pub struct AdminApp {
    pub api: Api,
    pub section: Section,
    pub fx: Option<FxQuote>,

    pub dashboard: Load<Dashboard>,
    pub portfolio: Load<Vec<PortfolioLot>>,
    pub lot_label: LotLabel,
    pub selected_lot: Option<Uuid>,

    pub contract_id: Option<Uuid>,
    pub contract: Load<ContractDetail>,
    pub payments_by_tenant: bool,
    pub note: Entity<TextInput>,
    pub contract_filter: Entity<TextInput>,

    pub conversations: Load<Vec<ConversationSummary>>,
    pub inbox_tab: usize,
    pub conversation_id: Option<Uuid>,
    pub conversation: Load<ConversationDetail>,
    pub reply: Entity<TextInput>,
    pub sending: bool,

    pub editor: EditorState,
    pub map: MapState,
    pub toast: Option<(SharedString, bool)>,
    toast_seq: u64,
}

impl AdminApp {
    pub fn new(api: Api, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |placeholder: &'static str, cx: &mut Context<Self>| {
            let input = cx.new(|cx| TextInput::new(placeholder, cx));
            // Redibujar la vista cuando cambia el texto (botones habilitados, vista previa).
            cx.observe(&input, |_, _, cx| cx.notify()).detach();
            input
        };
        let reply = input("Escribí tu respuesta y apretá Enter", cx);
        cx.subscribe_in(&reply, window, |this, _, ev: &InputEvent, _, cx| match ev {
            InputEvent::Submit => this.send_reply(cx),
        })
        .detach();
        let note = input("Agregar una nota interna", cx);
        cx.subscribe_in(&note, window, |this, _, ev: &InputEvent, _, cx| match ev {
            InputEvent::Submit => this.add_note(cx),
        })
        .detach();
        let contract_filter = input("Buscar por calle o inquilino", cx);

        let editor = EditorState {
            property_id: None,
            property: Load::Idle,
            title: input("Título del aviso", cx),
            price: input("Precio", cx),
            rooms: input("Ambientes", cx),
            area: input("m²", cx),
            description: input("Descripción", cx),
            operation: Operation::Rent,
            currency: Currency::Ars,
            status: PublishStatus::Draft,
            featured: false,
            saving: false,
        };

        let mut app = Self {
            api,
            section: Section::Dashboard,
            fx: None,
            dashboard: Load::Idle,
            portfolio: Load::Idle,
            lot_label: LotLabel::Street,
            selected_lot: None,
            contract_id: None,
            contract: Load::Idle,
            payments_by_tenant: false,
            note,
            contract_filter,
            conversations: Load::Idle,
            inbox_tab: 0,
            conversation_id: None,
            conversation: Load::Idle,
            reply,
            sending: false,
            editor,
            map: MapState::default(),
            toast: None,
            toast_seq: 0,
        };
        app.load_section(cx);
        app
    }

    pub fn fx_rate(&self) -> Option<FxRate> {
        self.fx.as_ref().map(|q| q.rate)
    }

    // -----------------------------------------------------------------------
    // Carga de datos

    /// Llama a la API en segundo plano y aplica el resultado.
    pub fn fetch<T, F>(&mut self, path: String, cx: &mut Context<Self>, apply: F)
    where
        T: DeserializeOwned + Send + 'static,
        F: FnOnce(&mut Self, Result<T>, &mut Context<Self>) + 'static,
    {
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { api.get::<T>(&path) })
                .await;
            this.update(cx, |this, cx| {
                apply(this, result, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Ejecuta una escritura en segundo plano (POST/PUT) y aplica el resultado.
    pub fn run<T, W, F>(&mut self, cx: &mut Context<Self>, work: W, apply: F)
    where
        T: Send + 'static,
        W: FnOnce(&Api) -> Result<T> + Send + 'static,
        F: FnOnce(&mut Self, Result<T>, &mut Context<Self>) + 'static,
    {
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { work(&api) })
                .await;
            this.update(cx, |this, cx| {
                apply(this, result, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn load_fx(&mut self, cx: &mut Context<Self>) {
        self.fetch("/fx".into(), cx, |this, r: Result<FxQuote>, _| {
            if let Ok(q) = r {
                this.fx = Some(q);
            }
        });
    }

    pub fn load_dashboard(&mut self, cx: &mut Context<Self>) {
        self.dashboard = Load::Loading;
        self.fetch("/dashboard".into(), cx, |this, r: Result<Dashboard>, _| {
            if let Ok(d) = &r
                && let Some(fx) = &d.fx
            {
                this.fx = Some(fx.clone());
            }
            this.dashboard = Load::from_result(r);
        });
    }

    pub fn load_portfolio(&mut self, cx: &mut Context<Self>) {
        if !self.portfolio.ready().is_some() {
            self.portfolio = Load::Loading;
        }
        self.fetch(
            "/portfolio".into(),
            cx,
            |this, r: Result<Vec<PortfolioLot>>, cx| {
                this.portfolio = Load::from_result(r);
                let Some(lots) = this.portfolio.ready() else {
                    return;
                };
                // Elegir algo útil para mostrar de entrada.
                let first_lot = lots
                    .iter()
                    .find(|l| l.status == LotStatus::Overdue)
                    .or(lots.first())
                    .map(|l| l.property_id);
                let worst_contract = lots
                    .iter()
                    .filter_map(|l| l.contract.as_ref())
                    .max_by_key(|c| c.overdue_debt.cents)
                    .map(|c| c.contract_id);
                let first_published = lots
                    .iter()
                    .find(|l| l.publish_status == PublishStatus::Published)
                    .or(lots.first())
                    .map(|l| l.property_id);
                this.map.fit(lots);
                if this.selected_lot.is_none() {
                    this.selected_lot = first_lot;
                }
                if this.contract_id.is_none() {
                    this.contract_id = worst_contract;
                    if this.section == Section::Payments {
                        this.load_contract(cx);
                    }
                }
                if this.editor.property_id.is_none() {
                    this.editor.property_id = first_published;
                    if this.section == Section::Web {
                        this.load_property(cx);
                    }
                }
            },
        );
    }

    pub fn load_contract(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.contract_id else {
            return;
        };
        self.contract = Load::Loading;
        self.fetch(
            format!("/contracts/{id}"),
            cx,
            move |this, r: Result<ContractDetail>, _| {
                if this.contract_id == Some(id) {
                    this.contract = Load::from_result(r);
                }
            },
        );
    }

    pub fn load_conversations(&mut self, cx: &mut Context<Self>) {
        if self.conversations.ready().is_none() {
            self.conversations = Load::Loading;
        }
        self.fetch(
            "/conversations".into(),
            cx,
            |this, r: Result<Vec<ConversationSummary>>, cx| {
                this.conversations = Load::from_result(r);
                if this.conversation_id.is_none()
                    && let Some(first) = this.conversations.ready().and_then(|c| c.first())
                {
                    this.conversation_id = Some(first.conversation_id);
                    this.load_conversation(cx);
                }
            },
        );
    }

    pub fn load_conversation(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.conversation_id else {
            return;
        };
        if self
            .conversation
            .ready()
            .is_none_or(|c| c.summary.conversation_id != id)
        {
            self.conversation = Load::Loading;
        }
        self.fetch(
            format!("/conversations/{id}"),
            cx,
            move |this, r: Result<ConversationDetail>, _| {
                if this.conversation_id == Some(id) {
                    this.conversation = Load::from_result(r);
                }
            },
        );
    }

    pub fn load_property(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.editor.property_id else {
            return;
        };
        self.editor.property = Load::Loading;
        self.fetch(
            format!("/properties/{id}"),
            cx,
            move |this, r: Result<PropertyDetail>, cx| {
                if this.editor.property_id == Some(id) {
                    if let Ok(p) = &r {
                        this.fill_editor(&p.edit.clone(), cx);
                    }
                    this.editor.property = Load::from_result(r);
                }
            },
        );
    }

    /// Carga lo que necesita la sección actual (y lo que falta en general).
    pub fn load_section(&mut self, cx: &mut Context<Self>) {
        if self.fx.is_none() {
            self.load_fx(cx);
        }
        match self.section {
            Section::Dashboard => {
                self.load_dashboard(cx);
                self.load_portfolio(cx);
            }
            Section::Map => self.load_portfolio(cx),
            Section::Payments => {
                self.load_portfolio(cx);
                self.load_contract(cx);
            }
            Section::Inbox => {
                self.load_conversations(cx);
                self.load_conversation(cx);
                if self.portfolio.is_idle() {
                    self.load_portfolio(cx);
                }
            }
            Section::Web => {
                self.load_portfolio(cx);
                self.load_property(cx);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Navegación

    pub fn go(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        self.load_section(cx);
        cx.notify();
    }

    pub fn open_contract(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.contract_id = Some(id);
        self.section = Section::Payments;
        self.load_contract(cx);
        if self.portfolio.is_idle() {
            self.load_portfolio(cx);
        }
        cx.notify();
    }

    pub fn open_conversation(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.conversation_id = Some(id);
        self.section = Section::Inbox;
        self.load_conversations(cx);
        self.load_conversation(cx);
        cx.notify();
    }

    pub fn open_property(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.editor.property_id = Some(id);
        self.section = Section::Web;
        self.load_property(cx);
        cx.notify();
    }

    /// Abre la ficha que corresponde a un lote: el contrato si está alquilado,
    /// si no la propiedad en el editor.
    pub fn open_lot(&mut self, property_id: Uuid, cx: &mut Context<Self>) {
        let contract = self
            .portfolio
            .ready()
            .and_then(|lots| lots.iter().find(|l| l.property_id == property_id))
            .and_then(|l| l.contract.as_ref().map(|c| c.contract_id));
        match contract {
            Some(c) => self.open_contract(c, cx),
            None => self.open_property(property_id, cx),
        }
    }

    pub fn show_on_map(&mut self, property_id: Uuid, cx: &mut Context<Self>) {
        if let Some(lot) = self
            .portfolio
            .ready()
            .and_then(|lots| lots.iter().find(|l| l.property_id == property_id))
        {
            self.map.center_on(lot.location, 17);
            self.map.hovered = Some(property_id);
        }
        self.go(Section::Map, cx);
    }

    pub fn notify_toast(
        &mut self,
        text: impl Into<SharedString>,
        error: bool,
        cx: &mut Context<Self>,
    ) {
        self.toast = Some((text.into(), error));
        self.toast_seq += 1;
        let seq = self.toast_seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            this.update(cx, |this, cx| {
                if this.toast_seq == seq {
                    this.toast = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    // -----------------------------------------------------------------------
    // Acciones

    pub fn send_reply(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.conversation_id else {
            return;
        };
        let body = self.reply.read(cx).text().trim().to_string();
        if body.is_empty() || self.sending {
            return;
        }
        self.sending = true;
        cx.notify();
        self.run(
            cx,
            move |api| {
                api.post::<_, Message>(
                    &format!("/conversations/{id}/messages"),
                    &NewMessage { body },
                )
            },
            move |this, r, cx| {
                this.sending = false;
                match r {
                    Ok(msg) => {
                        this.reply.update(cx, |input, cx| input.set_text("", cx));
                        if let Some(conv) = this.conversation.ready_mut()
                            && conv.summary.conversation_id == id
                        {
                            conv.messages.push(msg);
                        }
                        this.load_conversations(cx);
                    }
                    Err(e) => this.notify_toast(format!("No se pudo enviar: {e:#}"), true, cx),
                }
            },
        );
    }

    pub fn close_conversation(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.conversation_id else {
            return;
        };
        self.run(
            cx,
            move |api| api.post_empty(&format!("/conversations/{id}/close"), &()),
            move |this, r, cx| match r {
                Ok(()) => {
                    this.notify_toast("Conversación marcada como resuelta", false, cx);
                    this.load_conversations(cx);
                    this.load_conversation(cx);
                }
                Err(e) => this.notify_toast(format!("No se pudo cerrar: {e:#}"), true, cx),
            },
        );
    }

    pub fn add_note(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.contract_id else {
            return;
        };
        let body = self.note.read(cx).text().trim().to_string();
        if body.is_empty() {
            return;
        }
        self.run(
            cx,
            move |api| api.post_empty(&format!("/contracts/{id}/notes"), &NewMessage { body }),
            move |this, r, cx| match r {
                Ok(()) => {
                    this.note.update(cx, |input, cx| input.set_text("", cx));
                    this.load_contract(cx);
                }
                Err(e) => this.notify_toast(format!("No se pudo guardar la nota: {e:#}"), true, cx),
            },
        );
    }

    pub fn reconcile(&mut self, payment: Uuid, cx: &mut Context<Self>) {
        self.run(
            cx,
            move |api| api.post_empty(&format!("/payments/{payment}/reconcile"), &()),
            move |this, r, cx| match r {
                Ok(()) => {
                    this.notify_toast("Pago conciliado y acreditado", false, cx);
                    this.load_contract(cx);
                    this.load_portfolio(cx);
                    this.dashboard = Load::Idle;
                }
                Err(e) => this.notify_toast(format!("No se pudo conciliar: {e:#}"), true, cx),
            },
        );
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.load_fx(cx);
        match self.section {
            Section::Dashboard => {
                self.load_dashboard(cx);
                self.load_portfolio(cx);
            }
            Section::Map => self.load_portfolio(cx),
            Section::Payments => {
                self.load_portfolio(cx);
                self.load_contract(cx);
            }
            Section::Inbox => {
                self.load_conversations(cx);
                self.load_conversation(cx);
            }
            Section::Web => {
                self.load_portfolio(cx);
                self.load_property(cx);
            }
        }
        cx.notify();
    }

    // -----------------------------------------------------------------------
    // Armado de la pantalla

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        // Preferir la bandeja cargada (está al día después de responder).
        let unread = self
            .conversations
            .ready()
            .map(|c| c.iter().filter(|c| c.awaiting_reply && !c.closed).count() as i64)
            .or_else(|| self.dashboard.ready().map(|d| d.open_conversations))
            .unwrap_or(0);
        let mut nav = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(232.))
            .h_full()
            .px(px(14.))
            .py(px(20.))
            .gap(px(2.))
            .bg(t.surface)
            .border_r_1()
            .border_color(t.line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(10.))
                    .pt(px(4.))
                    .pb(px(22.))
                    .child(
                        div()
                            .size(px(30.))
                            .rounded(px(8.))
                            .bg(t.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon("casa", 20., t.surface)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("Inmobiliaria"),
                            )
                            .child(ui::muted(&t, 12., "Oficina central")),
                    ),
            );
        for section in Section::ALL {
            let on = section == self.section;
            let hover_bg = t.surface2;
            let hover_ink = t.ink;
            let mut item = div()
                .id(section.label())
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(10.))
                .py(px(9.))
                .rounded(px(7.))
                .text_size(px(14.))
                .cursor_pointer()
                .child(icon(
                    section.icon(),
                    18.,
                    if on { t.accent } else { t.muted },
                ))
                .child(div().flex_1().child(section.label()))
                .on_click(cx.listener(move |this, _, _, cx| this.go(section, cx)));
            item = if on {
                item.bg(t.accent_soft)
                    .text_color(t.accent)
                    .font_weight(FontWeight::SEMIBOLD)
            } else {
                item.text_color(t.muted)
                    .font_weight(FontWeight::MEDIUM)
                    .hover(move |s| s.bg(hover_bg).text_color(hover_ink))
            };
            if section == Section::Inbox && unread > 0 {
                item = item.child(
                    div()
                        .px(px(7.))
                        .py(px(1.))
                        .rounded(px(10.))
                        .bg(t.accent)
                        .text_color(t.surface)
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(unread.to_string()),
                );
            }
            nav = nav.child(item);
        }
        nav.child(div().flex_1()).child(
            div()
                .px(px(10.))
                .text_size(px(11.))
                .text_color(t.muted)
                .child(SharedString::from(format!("API: {}", self.api.base()))),
        )
    }

    /// Encabezado común: título, subtítulo, controles de la sección, cotización,
    /// recargar, modo día/noche y usuario.
    pub fn header(
        &self,
        title: impl Into<SharedString>,
        subtitle: impl Into<SharedString>,
        extra: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = Theme::get(cx);
        let mep = match &self.fx {
            Some(q) => format!(
                "Dólar {} {}",
                q.kind,
                format::money(domain::Money::new(q.rate.ars_per_usd_cents, Currency::Ars))
            ),
            None => "Sin cotización".into(),
        };
        let mep_tip = self
            .fx
            .as_ref()
            .map(|q| {
                format!(
                    "Cotización usada para convertir montos ({}, {})",
                    q.source.as_deref().unwrap_or("sin fuente"),
                    format::date_time(q.as_of)
                )
            })
            .unwrap_or_default();
        let icon_button = |id: &'static str, name: &'static str, t: &Theme| {
            let hover = t.surface2;
            div()
                .id(id)
                .size(px(40.))
                .flex_none()
                .rounded(px(8.))
                .border_1()
                .border_color(t.line)
                .bg(t.surface)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(icon(name, 18., t.ink))
        };
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(16.))
            .px(px(32.))
            .py(px(16.))
            .bg(t.surface)
            .border_b_1()
            .border_color(t.line)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(200.))
                    .child(ui::h1(title))
                    .child(ui::muted(&t, 13., subtitle)),
            )
            .children(extra)
            .child(
                div()
                    .id("mep")
                    .px(px(12.))
                    .py(px(9.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(t.line)
                    .text_size(px(13.))
                    .text_color(t.muted)
                    .whitespace_nowrap()
                    .child(SharedString::from(mep))
                    .tooltip(move |_, cx| crate::views::Tip::view(mep_tip.clone(), cx)),
            )
            .child(
                icon_button("refresh", "recargar", &t)
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(cx)))
                    .tooltip(|_, cx| crate::views::Tip::view("Recargar datos", cx)),
            )
            .child(
                icon_button("theme", if t.dark { "sol" } else { "luna" }, &t)
                    .on_click(|_, _, cx| Theme::toggle(cx))
                    .tooltip(move |_, cx| {
                        crate::views::Tip::view(
                            if Theme::get(cx).dark {
                                "Cambiar a modo día"
                            } else {
                                "Cambiar a modo noche"
                            },
                            cx,
                        )
                    }),
            )
            .child(
                div()
                    .size(px(36.))
                    .flex_none()
                    .rounded_full()
                    .bg(t.accent_soft)
                    .text_color(t.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("LM"),
            )
    }

    fn render_toast(&self, cx: &App) -> Option<impl IntoElement> {
        let t = Theme::get(cx);
        self.toast.as_ref().map(|(text, error)| {
            div()
                .absolute()
                .bottom(px(24.))
                .right(px(24.))
                .max_w(px(420.))
                .px(px(16.))
                .py(px(12.))
                .rounded(px(10.))
                .border_1()
                .border_color(if *error { t.danger } else { t.line })
                .bg(if *error { t.danger_soft } else { t.surface })
                .text_color(if *error { t.danger } else { t.ink })
                .text_size(px(14.))
                .shadow_md()
                .child(text.clone())
        })
    }
}

impl Render for AdminApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        let content = match self.section {
            Section::Dashboard => self.render_dashboard(window, cx),
            Section::Map => self.render_map(window, cx),
            Section::Inbox => self.render_inbox(window, cx),
            Section::Payments => self.render_payments(window, cx),
            Section::Web => self.render_editor(window, cx),
        };
        div()
            .relative()
            .flex()
            .size_full()
            .font_family(FONT)
            .bg(t.bg)
            .text_color(t.ink)
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(content),
            )
            .children(self.render_toast(cx))
    }
}
