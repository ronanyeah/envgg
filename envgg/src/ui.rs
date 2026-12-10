use anyhow::Context as _;
use envgg_core::{
    SecretInfo, add_secret_to_keyring, delete_secret_from_keyring, get_secret_from_keyring,
};
use gpui_kit::{
    assets::Assets,
    component as gpui_component,
    component::{
        ActiveTheme, IconName, Root, Sizable, StyledExt, Theme, ThemeMode, TitleBar, WindowExt,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, InputState},
        label::Label,
        list::{List, ListDelegate, ListItem, ListState},
        v_flex,
    },
    gpui,
    gpui::{
        App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement,
        IntoElement, ParentElement, Render, SharedString, Size, Styled, Window, WindowBounds,
        WindowOptions, div, px, size,
    },
};

#[derive(IntoElement)]
struct SecretListItem {
    base: ListItem,
    secret: SharedString,
    detail: Option<SharedString>,
    viewer: Entity<SecretsViewer>,
}

impl SecretListItem {
    pub fn new(
        id: impl Into<gpui::ElementId>,
        secret: SharedString,
        detail: Option<SharedString>,
        viewer: Entity<SecretsViewer>,
    ) -> Self {
        SecretListItem {
            secret,
            detail,
            base: ListItem::new(id),
            viewer,
        }
    }
}

fn format_timestamp(time: chrono::DateTime<chrono::Utc>) -> String {
    time.with_timezone(&chrono::Local)
        .format("%d/%m/%Y %H:%M")
        .to_string()
}

impl gpui_component::Selectable for SecretListItem {
    fn selected(self, _selected: bool) -> Self {
        self
    }

    fn is_selected(&self) -> bool {
        false
    }
}

impl gpui::RenderOnce for SecretListItem {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            base,
            secret,
            detail,
            viewer,
        } = self;
        let name = secret.to_string();

        base.px_2()
            .py_1()
            .overflow_x_hidden()
            .border_1()
            .rounded(cx.theme().radius)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_color(cx.theme().foreground)
                    .child(
                        h_flex().gap_2().child(
                            v_flex()
                                .gap_1()
                                .max_w(px(500.))
                                .overflow_x_hidden()
                                .flex_nowrap()
                                .child(Label::new(name.clone()).whitespace_nowrap()),
                        ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .children(detail.map(|detail| {
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(detail)
                            }))
                            .child({
                                let name = name.clone();
                                let viewer = viewer.clone();
                                Button::new(SharedString::from(format!("copy-key-{}", name)))
                                    .icon(IconName::Copy)
                                    .label("Key")
                                    .small()
                                    .tooltip("Copy key name")
                                    .on_click(move |_, window, cx| {
                                        viewer.update(cx, |v, cx| {
                                            v.handle_copy_key(name.clone(), window, cx);
                                        });
                                    })
                            })
                            .child({
                                let name = name.clone();
                                let viewer = viewer.clone();
                                Button::new(SharedString::from(format!("copy-{}", name)))
                                    .icon(IconName::Copy)
                                    .label("Value")
                                    .small()
                                    .tooltip("Copy secret value")
                                    .on_click(move |_, window, cx| {
                                        viewer.update(cx, |v, cx| {
                                            v.handle_copy_secret(name.clone(), window, cx);
                                        });
                                    })
                            })
                            .child({
                                let name = name.clone();
                                let viewer = viewer.clone();
                                Button::new(SharedString::from(format!("edit-{}", name)))
                                    .label("Edit")
                                    .small()
                                    .tooltip("Edit secret")
                                    .on_click(move |_, window, cx| {
                                        viewer.update(cx, |v, cx| {
                                            v.open_edit_dialog(name.clone(), window, cx);
                                        });
                                    })
                            })
                            .child({
                                Button::new(SharedString::from(format!("delete-{}", name)))
                                    .icon(IconName::Close)
                                    .small()
                                    .tooltip("Delete secret")
                                    .on_click(move |_, window, cx| {
                                        viewer.update(cx, |v, cx| {
                                            v.show_delete_confirmation(name.clone(), window, cx);
                                        });
                                    })
                            }),
                    ),
            )
    }
}

#[derive(Clone, Copy, PartialEq)]
enum SortKey {
    Name,
    Created,
    Updated,
}

struct SecretListDelegate {
    secrets: Vec<SecretInfo>,
    filtered_secrets: Vec<SecretInfo>,
    query: SharedString,
    sort_key: SortKey,
    descending: bool,
    viewer: Entity<SecretsViewer>,
}

impl SecretListDelegate {
    fn new(secrets: Vec<SecretInfo>, viewer: Entity<SecretsViewer>) -> Self {
        let mut delegate = Self {
            filtered_secrets: Vec::new(),
            secrets,
            query: "".into(),
            sort_key: SortKey::Name,
            descending: false,
            viewer,
        };
        delegate.filter("");
        delegate
    }

    fn update_secrets(&mut self, secrets: Vec<SecretInfo>) {
        self.secrets = secrets;
        // Re-apply current filter
        self.filter(self.query.clone());
    }

    fn filter(&mut self, query: impl Into<SharedString>) {
        self.query = query.into();
        let query = self.query.to_lowercase();
        self.filtered_secrets = self
            .secrets
            .iter()
            .filter(|secret| secret.name.to_lowercase().contains(&query))
            .cloned()
            .collect();
        match self.sort_key {
            SortKey::Name => self
                .filtered_secrets
                .sort_by_cached_key(|s| s.name.to_lowercase()),
            SortKey::Created => self.filtered_secrets.sort_by_key(|s| s.created),
            SortKey::Updated => self.filtered_secrets.sort_by_key(|s| s.updated),
        }
        if self.descending {
            self.filtered_secrets.reverse();
        }
    }

    /// Selecting the active key reverses it; selecting another starts
    /// ascending for names and newest-first for dates.
    fn sort_by(&mut self, key: SortKey) {
        if self.sort_key == key {
            self.descending = !self.descending;
        } else {
            self.sort_key = key;
            self.descending = key != SortKey::Name;
        }
        self.filter(self.query.clone());
    }
}

impl ListDelegate for SecretListDelegate {
    type Item = SecretListItem;

    fn sections_count(&self, _: &App) -> usize {
        1
    }

    fn items_count(&self, _section: usize, _: &App) -> usize {
        self.filtered_secrets.len()
    }

    fn perform_search(
        &mut self,
        query: &str,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> gpui::Task<()> {
        self.filter(query.to_owned());
        gpui::Task::ready(())
    }

    fn set_selected_index(
        &mut self,
        _ix: Option<gpui_component::IndexPath>,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) {
        cx.notify();
    }

    fn render_item(
        &mut self,
        ix: gpui_component::IndexPath,
        _: &mut Window,
        _cx: &mut Context<'_, ListState<SecretListDelegate>>,
    ) -> Option<Self::Item> {
        self.filtered_secrets.get(ix.row).map(|secret| {
            let detail = match self.sort_key {
                SortKey::Name => None,
                SortKey::Created => Some(format_timestamp(secret.created)),
                SortKey::Updated => Some(format_timestamp(secret.updated)),
            };
            SecretListItem::new(
                ix,
                SharedString::from(secret.name.clone()),
                detail.map(SharedString::from),
                self.viewer.clone(),
            )
        })
    }

    fn loading(&self, _: &App) -> bool {
        false
    }
}

pub struct SecretsViewer {
    focus_handle: FocusHandle,
    secrets_list: Entity<ListState<SecretListDelegate>>,
}

impl SecretsViewer {
    pub fn new(secrets: Vec<SecretInfo>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let viewer = cx.entity().clone();
        let delegate = SecretListDelegate::new(secrets, viewer);
        let secrets_list = cx.new(|cx| ListState::new(delegate, window, cx).searchable(true));

        Self {
            focus_handle: cx.focus_handle(),
            secrets_list,
        }
    }

    pub fn view(secrets: Vec<SecretInfo>, window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(secrets, window, cx))
    }

    fn show_delete_confirmation(
        &mut self,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity().clone();

        window.open_alert_dialog(cx, move |alert, _, _| {
            let name = name.clone();
            let view = view.clone();

            alert
                .confirm()
                .title("Delete Secret")
                .description(format!(
                    "Are you sure you want to delete the secret '{}'?",
                    name
                ))
                .on_ok(move |_, window, cx| {
                    view.update(cx, |this, cx| {
                        this.handle_delete_secret(name.clone(), window, cx);
                    });
                    true
                })
                .on_cancel(|_, _, _| true)
        });
    }

    fn handle_delete_secret(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let task =
            cx.spawn_in(
                window,
                async move |view_entity, window| match delete_secret_from_keyring(&name) {
                    Ok(_) => {
                        Self::refresh_secrets_with_notification(
                            view_entity,
                            window,
                            name,
                            "deleted",
                        )
                        .await;
                    }
                    Err(e) => {
                        Self::show_error_notification(
                            view_entity,
                            window,
                            format!("Error deleting secret: {}", e),
                        )
                        .await;
                    }
                },
            );
        task.detach();
    }

    fn handle_copy_key(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        // Write inside the click event: Wayland ignores clipboard writes that
        // arrive after the input event they belong to.
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(name.clone()));
        window.push_notification(format!("Key name '{}' copied to clipboard", name), cx);
    }

    fn handle_copy_secret(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        // Write inside the click event: Wayland ignores clipboard writes that
        // arrive after the input event they belong to.
        match get_secret_from_keyring(&name) {
            Ok(value) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                window.push_notification(format!("Secret '{}' copied to clipboard", name), cx);
            }
            Err(e) => {
                window.push_notification(format!("Error copying secret: {}", e), cx);
            }
        }
    }

    async fn refresh_secrets_with_notification(
        view_entity: gpui::WeakEntity<Self>,
        window: &mut gpui::AsyncWindowContext,
        secret_name: String,
        operation: &str,
    ) {
        match envgg_core::list_secrets() {
            Ok(secrets) => {
                _ = view_entity.update_in(window, move |view_ref, window, cx| {
                    view_ref.refresh_secrets(secrets, cx);
                    window.push_notification(
                        format!("Secret '{}' {} successfully", secret_name, operation),
                        cx,
                    );
                });
            }
            Err(e) => {
                Self::show_error_notification(
                    view_entity,
                    window,
                    format!("Error refreshing secrets: {}", e),
                )
                .await;
            }
        }
    }

    fn refresh_secrets(&mut self, secrets: Vec<SecretInfo>, cx: &mut Context<Self>) {
        self.secrets_list.update(cx, |list, cx| {
            list.delegate_mut().update_secrets(secrets);
            cx.notify();
        });
    }

    async fn show_error_notification(
        view_entity: gpui::WeakEntity<Self>,
        window: &mut gpui::AsyncWindowContext,
        message: String,
    ) {
        _ = view_entity.update_in(window, move |_, window, cx| {
            window.push_notification(message, cx);
        });
    }

    fn open_add_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_secret_dialog(None, window, cx);
    }

    fn open_edit_dialog(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        match get_secret_from_keyring(&name) {
            Ok(value) => self.open_secret_dialog(Some((name, value)), window, cx),
            Err(e) => {
                window.push_notification(format!("Error loading secret '{}': {}", name, e), cx);
            }
        }
    }

    fn open_secret_dialog(
        &mut self,
        existing: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_edit = existing.is_some();
        let (initial_key, initial_value) = existing.unwrap_or_default();
        let view = cx.entity().clone();
        let key_input = cx.new(|cx| {
            let state = InputState::new(window, cx).placeholder("Key name (e.g., API_KEY)");
            if initial_key.is_empty() {
                state
            } else {
                state.default_value(initial_key)
            }
        });
        let value_input = cx.new(|cx| {
            let state = InputState::new(window, cx)
                .placeholder("Secret value")
                .masked(true);
            if initial_value.is_empty() {
                state
            } else {
                state.default_value(initial_value)
            }
        });

        window.open_dialog(cx, move |dialog, _window, _cx| {
            let view = view.clone();
            let key_input_btn = key_input.clone();
            let value_input_btn = value_input.clone();

            let form_content = v_flex()
                .gap_4()
                .child(
                    v_flex()
                        .gap_2()
                        .child(Label::new("Key Name"))
                        .child(Input::new(&key_input).disabled(is_edit)),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(Label::new("Secret Value"))
                        .child(Input::new(&value_input).mask_toggle()),
                );

            dialog
                .title(if is_edit {
                    "Edit Secret"
                } else {
                    "Add New Secret"
                })
                .child(form_content)
                .footer(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .children(Self::create_secret_dialog_buttons(
                            view.clone(),
                            key_input_btn.clone(),
                            value_input_btn.clone(),
                            is_edit,
                        )),
                )
        });
    }

    fn create_secret_dialog_buttons(
        view: Entity<Self>,
        key_input: Entity<InputState>,
        value_input: Entity<InputState>,
        is_edit: bool,
    ) -> Vec<Button> {
        vec![
            Button::new("cancel")
                .label("Cancel")
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                }),
            Button::new("save")
                .label(if is_edit { "Save" } else { "Add Secret" })
                .primary()
                .on_click(move |_, window, cx| {
                    let key = key_input.read(cx).text().to_string();
                    let value = value_input.read(cx).text().to_string();

                    if !envgg_core::is_valid_env_var_name(&key) {
                        window.push_notification(
                            "Key must be in SCREAMING_CASE (uppercase letters, numbers, and underscores only, starting with a letter)",
                            cx,
                        );
                        return;
                    }

                    if value.is_empty() {
                        window.push_notification("Key and value cannot be empty", cx);
                        return;
                    }

                    window.close_dialog(cx);

                    let operation = if is_edit { "updated" } else { "added" };
                    view.update(cx, move |this, cx| {
                        this.handle_save_secret(key, value, operation, window, cx);
                    });
                }),
        ]
    }

    fn handle_save_secret(
        &mut self,
        key: String,
        value: String,
        operation: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let task = cx.spawn_in(
            window,
            async move |view_entity, window| match add_secret_to_keyring(&key, &value) {
                Ok(_) => {
                    Self::refresh_secrets_with_notification(view_entity, window, key, operation)
                        .await;
                }
                Err(e) => {
                    Self::show_error_notification(
                        view_entity,
                        window,
                        format!("Error saving secret: {}", e),
                    )
                    .await;
                }
            },
        );
        task.detach();
    }
}

impl Focusable for SecretsViewer {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SecretsViewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (active_key, descending) = {
            let delegate = self.secrets_list.read(cx).delegate();
            (delegate.sort_key, delegate.descending)
        };
        let sort_buttons = [
            ("sort-name", "Name", SortKey::Name),
            ("sort-created", "Created", SortKey::Created),
            ("sort-updated", "Updated", SortKey::Updated),
        ]
        .map(|(id, label, key)| {
            let mut button =
                Button::new(id)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.secrets_list.update(cx, |list, cx| {
                            list.delegate_mut().sort_by(key);
                            cx.notify();
                        });
                        cx.notify();
                    }));
            if key == active_key {
                button = button.icon(if descending {
                    IconName::ArrowDown
                } else {
                    IconName::ArrowUp
                });
            }
            button
        });
        v_flex()
            .track_focus(&self.focus_handle)
            .size_full()
            .gap_4()
            .p_4()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(div().text_xl().font_bold().child("envgg"))
                    .child(
                        h_flex().gap_2().children(sort_buttons).child(
                            Button::new("add-secret-btn")
                                .icon(IconName::Plus)
                                .label("Add Secret")
                                .primary()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_add_dialog(window, cx);
                                })),
                        ),
                    ),
            )
            .child(
                List::new(&self.secrets_list)
                    .p(px(8.))
                    .flex_1()
                    .w_full()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius),
            )
    }
}

struct AppRoot {
    view: gpui::AnyView,
}

impl AppRoot {
    pub fn new(view: impl Into<gpui::AnyView>) -> Self {
        Self { view: view.into() }
    }
}

impl Render for AppRoot {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .child(TitleBar::new())
            .child(div().flex_1().child(self.view.clone()))
    }
}

pub fn open_secrets_viewer() -> anyhow::Result<()> {
    let secrets = envgg_core::list_secrets().context("failed to load secrets")?;

    let app = gpui_kit::application().with_assets(Assets);

    app.run(move |cx| {
        gpui_kit::init(cx);

        cx.activate(true);

        Theme::change(ThemeMode::Dark, None, cx);

        let window_size = size(px(800.0), px(600.0));
        let window_size = if let Some(display) = cx.primary_display() {
            let display_size = display.bounds().size;
            Size {
                width: window_size.width.min(display_size.width * 0.85),
                height: window_size.height.min(display_size.height * 0.85),
            }
        } else {
            window_size
        };

        let window_bounds = Bounds::centered(None, window_size, cx);
        let title = SharedString::from("envgg");

        cx.spawn(async move |cx| {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(window_bounds)),
                titlebar: Some(TitleBar::title_bar_options()),
                window_min_size: Some(Size {
                    width: px(480.),
                    height: px(320.),
                }),
                ..Default::default()
            };

            let window = cx
                .open_window(options, |window, cx| {
                    let view = SecretsViewer::view(secrets, window, cx);
                    let root = cx.new(|_cx| AppRoot::new(view));

                    cx.new(|cx| Root::new(root, window, cx))
                })
                .await?;

            window.update(cx, |_, window, _| {
                window.activate_window();
                window.set_window_title(&title);
            })?;

            Ok::<_, anyhow::Error>(())
        })
        .detach();
    });

    Ok(())
}
